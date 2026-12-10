# minesweeper

A classic logic game in which you need to find all the mines on the board.
Written in Rust with [egui](https://github.com/emilk/egui); runs on Windows, Linux and macOS.

## Features

- Three levels: 9×9 with 10 mines, 16×16 with 40 and 30×16 with 99
- The first click is always safe (the cell and its neighbours never hold a mine)
- Chord: open all neighbours of a number once enough flags are placed around it
- Level, sound setting, window position, best times and statistics are remembered between sessions
- Statistics window: click `Статистика` in the `Гра` menu to see games played, wins, win rate, best and average time for every level
- About window: click `Довідка` for the controls and the location of the settings file
- Light and dark themes, following the system setting
- Sound effects, synthesised in code (no audio files); can be switched off in the menu

## Controls

| Action                          | Input                              |
| ------------------------------- | ---------------------------------- |
| Open a cell                     | Left click                         |
| Place / remove a flag           | Right click                        |
| Open the neighbours of a number | Left or middle click on the number |
| New game                        | `F2` or click the face             |

## Settings file

Everything is stored in `minesweeper.ini` next to the executable. The file is
created with default values on the first start and read on every later start.
If the folder of the executable is not writable, the file is placed in the
per-user config folder instead (`%APPDATA%\minesweeper`,
`~/Library/Application Support/minesweeper` or `~/.config/minesweeper`).

```ini
[Game]
; 0 = 9x9, 1 = 16x16, 2 = 30x16
Level=1

[Sound]
Enabled=1

[Window]
; Top-left corner of the window
X=240
Y=120

[Records]
; Best times in milliseconds, empty = no record yet
Novice=23400
Amateur=
Expert=

[Stats]
; Finished games per level; WinTimeMs is the total time of won games
NoviceWon=5
NoviceLost=3
NoviceWinTimeMs=130000
```

Comments start with `;` or `#` and must be on their own line.

The file is rewritten when you change the level or sound, set a new record and
when the game closes (the window position is saved at that moment). Unknown or
broken lines are ignored. To reset something, edit or delete the file while the
game is closed; if the window ever opens off-screen, remove the `X` and `Y` lines.

## Building

```sh
cargo run --release
```

On Linux you need the ALSA development headers and `pkg-config`
(for example `sudo apt install libasound2-dev pkg-config`).

## Tests

```sh
cargo test
```

The game rules live in `src/game.rs` and are covered by unit tests
(safe first click, flood fill, chording, win and loss conditions, flags).
The ini parsing and generation in `src/settings.rs` are tested as well.

## Project layout

| File              | Purpose                                                  |
| ----------------- | -------------------------------------------------------- |
| `src/game.rs`     | Rules and board state, no UI                             |
| `src/app.rs`      | Window, menu, header and input handling                  |
| `src/draw.rs`     | Custom painting: cells, flags, mines, counters, the face |
| `src/audio.rs`    | Synthesised sound effects                                |
| `src/records.rs`  | Best times and per-level statistics                      |
| `src/settings.rs` | Reading and writing `minesweeper.ini`                    |

## License

See [LICENSE](LICENSE).
