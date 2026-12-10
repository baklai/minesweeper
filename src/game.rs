//! Game logic: board, mine placement, reveal / chord / flag rules.
//! Nothing in here knows about the UI.

use std::time::{Duration, SystemTime, UNIX_EPOCH};

// Per-cell state bits.
pub const MINE: u8 = 1;
pub const REVEALED: u8 = 2;
pub const FLAGGED: u8 = 4;
pub const EXPLODED: u8 = 8;

// Values returned by `Minesweeper::view` besides 0..=8 (revealed numbers).
pub const CELL_HIDDEN: u8 = 9;
pub const CELL_FLAG: u8 = 10;
pub const CELL_MINE: u8 = 11;
pub const CELL_EXPLODED: u8 = 12;
pub const CELL_WRONG_FLAG: u8 = 13;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum GameStatus {
    Ready,
    Playing,
    Won,
    Lost,
}

#[derive(Clone, Copy)]
pub struct Level {
    pub name: &'static str,
    pub width: usize,
    pub height: usize,
    pub mines: usize,
}

pub const LEVELS: [Level; 3] = [
    Level {
        name: "Новачок 9×9, 10 мін",
        width: 9,
        height: 9,
        mines: 10,
    },
    Level {
        name: "Аматор 16×16, 40 мін",
        width: 16,
        height: 16,
        mines: 40,
    },
    Level {
        name: "Профі 30×16, 99 мін",
        width: 30,
        height: 16,
        mines: 99,
    },
];

/// Small xorshift-based generator, good enough for placing mines.
struct Rng(u64);

impl Rng {
    fn new(seed: u32) -> Self {
        let mut z: u64 = (seed as u64).wrapping_add(0x9E37_79B9_7F4A_7C15);
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^= z >> 31;
        Self(if z == 0 { 0x2545_F491_4F6C_DD1D } else { z })
    }

    fn next_u64(&mut self) -> u64 {
        let mut x: u64 = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }
}

fn rand_seed() -> u32 {
    let d: Duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    d.subsec_nanos() ^ (d.as_secs() as u32)
}

pub struct Minesweeper {
    pub width: usize,
    pub height: usize,
    pub mines: usize,
    pub status: GameStatus,
    cells: Vec<u8>,
    adjacent: Vec<u8>,
    revealed_count: usize,
    flag_count: usize,
    rng: Rng,
}

impl Minesweeper {
    pub fn new(level: Level) -> Self {
        Self::with_seed(level, rand_seed())
    }

    /// Deterministic constructor, mainly for tests.
    pub fn with_seed(level: Level, seed: u32) -> Self {
        let total: usize = level.width * level.height;
        Self {
            width: level.width,
            height: level.height,
            mines: level.mines.min(total.saturating_sub(1)),
            status: GameStatus::Ready,
            cells: vec![0; total],
            adjacent: vec![0; total],
            revealed_count: 0,
            flag_count: 0,
            rng: Rng::new(seed),
        }
    }

    pub fn reset(&mut self, level: Level) {
        *self = Self::new(level);
    }

    pub fn active(&self) -> bool {
        matches!(self.status, GameStatus::Ready | GameStatus::Playing)
    }

    fn index(&self, x: usize, y: usize) -> Option<usize> {
        (x < self.width && y < self.height).then_some(y * self.width + x)
    }

    fn neighbors(&self, index: usize) -> Vec<usize> {
        let x: isize = (index % self.width) as isize;
        let y: isize = (index / self.width) as isize;
        let mut result: Vec<usize> = Vec::with_capacity(8);
        for dy in -1..=1 {
            for dx in -1..=1 {
                if dx == 0 && dy == 0 {
                    continue;
                }
                let (nx, ny) = (x + dx, y + dy);
                if nx >= 0 && nx < self.width as isize && ny >= 0 && ny < self.height as isize {
                    result.push(ny as usize * self.width + nx as usize);
                }
            }
        }
        result
    }

    /// Places mines after the first click so that the clicked cell and its
    /// neighbours are always safe (when the board is large enough for that).
    fn place_mines(&mut self, first: usize) {
        let mut protected: Vec<bool> = vec![false; self.cells.len()];
        protected[first] = true;
        for n in self.neighbors(first) {
            protected[n] = true;
        }

        let mut candidates: Vec<usize> = (0..self.cells.len()).filter(|&i| !protected[i]).collect();
        if candidates.len() < self.mines {
            candidates = (0..self.cells.len()).filter(|&i| i != first).collect();
        }

        for k in 0..self.mines {
            let j: usize = k + self.rng.below(candidates.len() - k);
            candidates.swap(k, j);
            self.cells[candidates[k]] |= MINE;
        }

        for i in 0..self.cells.len() {
            if self.cells[i] & MINE == 0 {
                self.adjacent[i] = self
                    .neighbors(i)
                    .iter()
                    .filter(|&&n| self.cells[n] & MINE != 0)
                    .count() as u8;
            }
        }
    }

    /// Opens a cell. Returns the number of cells that were opened.
    pub fn reveal(&mut self, x: usize, y: usize) -> usize {
        if !self.active() {
            return 0;
        }
        let Some(index) = self.index(x, y) else {
            return 0;
        };
        if self.cells[index] & (REVEALED | FLAGGED) != 0 {
            return 0;
        }
        if self.status == GameStatus::Ready {
            self.place_mines(index);
            self.status = GameStatus::Playing;
        }
        let opened: usize = self.reveal_cell(index);
        self.check_win();
        opened
    }

    fn reveal_cell(&mut self, index: usize) -> usize {
        if self.cells[index] & MINE != 0 {
            self.cells[index] |= EXPLODED;
            self.status = GameStatus::Lost;
            return 0;
        }
        let mut opened: usize = 0;
        let mut stack: Vec<usize> = vec![index];
        while let Some(i) = stack.pop() {
            if self.cells[i] & (REVEALED | FLAGGED) != 0 {
                continue;
            }
            self.cells[i] |= REVEALED;
            self.revealed_count += 1;
            opened += 1;
            if self.adjacent[i] == 0 {
                for n in self.neighbors(i) {
                    if self.cells[n] & (REVEALED | FLAGGED) == 0 {
                        stack.push(n);
                    }
                }
            }
        }
        opened
    }

    /// Returns `true` if the flag state actually changed.
    pub fn toggle_flag(&mut self, x: usize, y: usize) -> bool {
        if !self.active() {
            return false;
        }
        let Some(i) = self.index(x, y) else {
            return false;
        };
        if self.cells[i] & REVEALED != 0 {
            return false;
        }
        self.cells[i] ^= FLAGGED;
        if self.cells[i] & FLAGGED != 0 {
            self.flag_count += 1;
        } else {
            self.flag_count = self.flag_count.saturating_sub(1);
        }
        true
    }

    /// Opens all unflagged neighbours of a revealed number when the number of
    /// flags around it matches the number. Wrong flags can lose the game.
    pub fn chord(&mut self, x: usize, y: usize) -> usize {
        if self.status != GameStatus::Playing {
            return 0;
        }
        let Some(i) = self.index(x, y) else {
            return 0;
        };
        if self.cells[i] & REVEALED == 0 || self.adjacent[i] == 0 {
            return 0;
        }
        let neighbors: Vec<usize> = self.neighbors(i);
        let flagged: usize = neighbors
            .iter()
            .filter(|&&n| self.cells[n] & FLAGGED != 0)
            .count();
        if flagged != self.adjacent[i] as usize {
            return 0;
        }

        let mut opened: usize = 0;
        for n in neighbors {
            if self.cells[n] & (REVEALED | FLAGGED) == 0 {
                opened += self.reveal_cell(n);
                if self.status == GameStatus::Lost {
                    return opened;
                }
            }
        }
        self.check_win();
        opened
    }

    fn check_win(&mut self) {
        if self.status == GameStatus::Playing
            && self.revealed_count == self.cells.len() - self.mines
        {
            self.status = GameStatus::Won;
            for cell in &mut self.cells {
                if *cell & MINE != 0 {
                    *cell |= FLAGGED;
                }
            }
            self.flag_count = self.mines;
        }
    }

    /// Ends a running game as lost without an explosion (the timer ran out).
    /// Returns `true` if the game was actually running.
    pub fn time_out(&mut self) -> bool {
        if self.status == GameStatus::Playing {
            self.status = GameStatus::Lost;
            true
        } else {
            false
        }
    }

    /// What the UI should draw for a cell.
    pub fn view(&self, i: usize) -> u8 {
        let cell: u8 = self.cells[i];
        if self.status == GameStatus::Lost {
            if cell & EXPLODED != 0 {
                return CELL_EXPLODED;
            }
            if cell & MINE != 0 && cell & FLAGGED == 0 {
                return CELL_MINE;
            }
            if cell & FLAGGED != 0 && cell & MINE == 0 {
                return CELL_WRONG_FLAG;
            }
        }
        if cell & REVEALED != 0 {
            self.adjacent[i]
        } else if cell & FLAGGED != 0 {
            CELL_FLAG
        } else {
            CELL_HIDDEN
        }
    }

    pub fn mines_left(&self) -> isize {
        self.mines as isize - self.flag_count as isize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOVICE: Level = LEVELS[0];
    const AMATEUR: Level = LEVELS[1];

    fn mine_cells(g: &Minesweeper) -> Vec<usize> {
        (0..g.cells.len())
            .filter(|&i| g.cells[i] & MINE != 0)
            .collect()
    }

    fn xy(g: &Minesweeper, i: usize) -> (usize, usize) {
        (i % g.width, i / g.width)
    }

    #[test]
    fn mines_are_not_placed_before_the_first_click() {
        let g = Minesweeper::with_seed(NOVICE, 1);
        assert_eq!(g.status, GameStatus::Ready);
        assert!(mine_cells(&g).is_empty());
    }

    #[test]
    fn time_out_loses_only_a_running_game() {
        let mut g = Minesweeper::with_seed(NOVICE, 1);
        assert!(!g.time_out());
        assert_eq!(g.status, GameStatus::Ready);
        g.reveal(4, 4);
        assert!(g.time_out());
        assert_eq!(g.status, GameStatus::Lost);
        assert!(!g.time_out());
        assert!(!g.active());
    }

    #[test]
    fn first_click_and_its_neighbours_are_always_safe() {
        for seed in 0..300 {
            let mut g = Minesweeper::with_seed(NOVICE, seed);
            g.reveal(4, 4);
            assert_eq!(g.status, GameStatus::Playing, "seed {seed}");
            let first = 4 * g.width + 4;
            assert_eq!(g.cells[first] & MINE, 0);
            for n in g.neighbors(first) {
                assert_eq!(g.cells[n] & MINE, 0, "seed {seed}");
            }
        }
    }

    #[test]
    fn first_click_in_a_corner_is_safe() {
        for seed in 0..100 {
            let mut g = Minesweeper::with_seed(AMATEUR, seed);
            g.reveal(0, 0);
            assert_eq!(g.status, GameStatus::Playing, "seed {seed}");
        }
    }

    #[test]
    fn mine_count_matches_the_level() {
        for level in LEVELS {
            let mut g = Minesweeper::with_seed(level, 7);
            g.reveal(level.width / 2, level.height / 2);
            assert_eq!(mine_cells(&g).len(), level.mines);
            assert_eq!(g.mines_left(), level.mines as isize);
        }
    }

    #[test]
    fn crowded_board_still_gets_all_mines_and_a_safe_first_cell() {
        let level = Level {
            name: "test",
            width: 3,
            height: 3,
            mines: 8,
        };
        let mut g = Minesweeper::with_seed(level, 3);
        g.reveal(1, 1);
        assert_eq!(mine_cells(&g).len(), 8);
        assert_eq!(g.cells[4] & MINE, 0);
    }

    #[test]
    fn mines_are_clamped_so_one_cell_is_always_free() {
        let level = Level {
            name: "test",
            width: 2,
            height: 2,
            mines: 100,
        };
        assert_eq!(Minesweeper::with_seed(level, 0).mines, 3);
    }

    #[test]
    fn adjacent_numbers_match_a_brute_force_count() {
        let mut g = Minesweeper::with_seed(AMATEUR, 42);
        g.reveal(8, 8);
        for i in 0..g.cells.len() {
            if g.cells[i] & MINE != 0 {
                continue;
            }
            let expected = g
                .neighbors(i)
                .iter()
                .filter(|&&n| g.cells[n] & MINE != 0)
                .count() as u8;
            assert_eq!(g.adjacent[i], expected, "cell {i}");
        }
    }

    #[test]
    fn flood_fill_opens_the_whole_zero_region_and_its_border() {
        let mut g = Minesweeper::with_seed(AMATEUR, 5);
        let opened = g.reveal(8, 8);
        assert!(opened > 1, "the first click is a guaranteed zero");
        assert_eq!(opened, g.revealed_count);
        for i in 0..g.cells.len() {
            if g.cells[i] & REVEALED != 0 && g.adjacent[i] == 0 {
                for n in g.neighbors(i) {
                    assert_ne!(g.cells[n] & REVEALED, 0, "neighbour {n} of zero {i}");
                }
            }
        }
    }

    #[test]
    fn revealing_a_mine_loses_and_shows_all_mines() {
        let mut g = Minesweeper::with_seed(NOVICE, 9);
        g.reveal(4, 4);
        let mines = mine_cells(&g);
        let (x, y) = xy(&g, mines[0]);
        g.reveal(x, y);
        assert_eq!(g.status, GameStatus::Lost);
        assert_eq!(g.view(mines[0]), CELL_EXPLODED);
        for &m in &mines[1..] {
            assert_eq!(g.view(m), CELL_MINE);
        }
        // The game is over: nothing else can change.
        assert_eq!(g.reveal(0, 0), 0);
        assert!(!g.toggle_flag(0, 0));
    }

    #[test]
    fn wrong_flags_are_marked_after_a_loss() {
        let mut g = Minesweeper::with_seed(NOVICE, 11);
        g.reveal(4, 4);
        let safe_hidden = (0..g.cells.len())
            .find(|&i| g.cells[i] & (MINE | REVEALED) == 0)
            .expect("a safe hidden cell");
        let (sx, sy) = xy(&g, safe_hidden);
        assert!(g.toggle_flag(sx, sy));
        let mine = mine_cells(&g)[0];
        let (mx, my) = xy(&g, mine);
        g.reveal(mx, my);
        assert_eq!(g.status, GameStatus::Lost);
        assert_eq!(g.view(safe_hidden), CELL_WRONG_FLAG);
    }

    #[test]
    fn revealing_every_safe_cell_wins_and_flags_all_mines() {
        let mut g = Minesweeper::with_seed(NOVICE, 13);
        g.reveal(4, 4);
        for i in 0..g.cells.len() {
            if g.cells[i] & MINE == 0 {
                let (x, y) = xy(&g, i);
                g.reveal(x, y);
            }
        }
        assert_eq!(g.status, GameStatus::Won);
        assert_eq!(g.mines_left(), 0);
        for m in mine_cells(&g) {
            assert_eq!(g.view(m), CELL_FLAG);
        }
    }

    #[test]
    fn flags_toggle_and_are_counted() {
        let mut g = Minesweeper::with_seed(NOVICE, 2);
        assert!(g.toggle_flag(0, 0));
        assert_eq!(g.mines_left(), 9);
        assert_eq!(g.view(0), CELL_FLAG);
        assert!(g.toggle_flag(0, 0));
        assert_eq!(g.mines_left(), 10);
        assert_eq!(g.view(0), CELL_HIDDEN);
    }

    #[test]
    fn a_flagged_cell_cannot_be_revealed() {
        let mut g = Minesweeper::with_seed(NOVICE, 2);
        g.toggle_flag(0, 0);
        assert_eq!(g.reveal(0, 0), 0);
        assert_eq!(g.status, GameStatus::Ready);
    }

    #[test]
    fn revealed_cells_cannot_be_flagged() {
        let mut g = Minesweeper::with_seed(NOVICE, 2);
        g.reveal(4, 4);
        assert!(!g.toggle_flag(4, 4));
    }

    #[test]
    fn out_of_range_coordinates_are_ignored() {
        let mut g = Minesweeper::with_seed(NOVICE, 2);
        assert_eq!(g.reveal(99, 99), 0);
        assert!(!g.toggle_flag(99, 99));
        assert_eq!(g.chord(99, 99), 0);
        assert_eq!(g.status, GameStatus::Ready);
    }

    #[test]
    fn chord_needs_exactly_as_many_flags_as_the_number() {
        for seed in 0..100 {
            let mut g = Minesweeper::with_seed(AMATEUR, seed);
            g.reveal(8, 8);
            let Some(i) = (0..g.cells.len()).find(|&i| {
                g.cells[i] & REVEALED != 0
                    && g.adjacent[i] > 0
                    && g.neighbors(i)
                        .iter()
                        .any(|&n| g.cells[n] & (MINE | REVEALED) == 0)
            }) else {
                continue;
            };
            let (x, y) = xy(&g, i);

            assert_eq!(g.chord(x, y), 0, "no flags yet");

            for n in g.neighbors(i) {
                if g.cells[n] & MINE != 0 {
                    let (nx, ny) = xy(&g, n);
                    g.toggle_flag(nx, ny);
                }
            }
            let before = g.revealed_count;
            let opened = g.chord(x, y);
            assert!(opened > 0 && g.revealed_count > before);
            assert!(matches!(g.status, GameStatus::Playing | GameStatus::Won));
            for n in g.neighbors(i) {
                assert_ne!(
                    g.cells[n] & (REVEALED | MINE),
                    0,
                    "neighbour {n} left closed"
                );
            }
            return;
        }
        panic!("no suitable chord scenario found");
    }

    #[test]
    fn chord_with_a_wrong_flag_loses_the_game() {
        for seed in 0..200 {
            let mut g = Minesweeper::with_seed(AMATEUR, seed);
            g.reveal(8, 8);
            for i in 0..g.cells.len() {
                if g.cells[i] & REVEALED == 0 || g.adjacent[i] == 0 {
                    continue;
                }
                let safe_hidden: Vec<usize> = g
                    .neighbors(i)
                    .into_iter()
                    .filter(|&n| g.cells[n] & (MINE | REVEALED) == 0)
                    .collect();
                if safe_hidden.len() < g.adjacent[i] as usize {
                    continue;
                }
                for &n in safe_hidden.iter().take(g.adjacent[i] as usize) {
                    let (nx, ny) = xy(&g, n);
                    g.toggle_flag(nx, ny);
                }
                let (x, y) = xy(&g, i);
                g.chord(x, y);
                assert_eq!(g.status, GameStatus::Lost);
                return;
            }
        }
        panic!("no suitable scenario found");
    }

    #[test]
    fn the_same_seed_gives_the_same_board() {
        let mut a = Minesweeper::with_seed(AMATEUR, 77);
        let mut b = Minesweeper::with_seed(AMATEUR, 77);
        a.reveal(3, 3);
        b.reveal(3, 3);
        assert_eq!(mine_cells(&a), mine_cells(&b));
    }
}
