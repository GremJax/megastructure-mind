Fredrik H. Thorsteinson \
12/08/2026 \
CS F301

# Antibody Mind: A drone swarm assembly programming game

Antibody mind is a currently-under-development terminal-based assembly programming game, 
where the player is tasked with controlling and automating a fleet of processor-like drones.
Players must use the drones' small memories and limited world access to assemble crafting components,
defend their base, and explore the procedurally-generated environment, all through the use of subroutines.

The game is currently in its Alpha stage, where new features and improvements are added constantly.
The full language parser, interpreter, and executor are currently implemented, as well as the early crafting,
exploring, and defending game loops. The game also features a customized graphics engine, audio, and save functionality.

## File summaries
Listed below are the project's directories and files, each accompanied by an explanation of function and development.

### `audio`
This folder simply contains all the audio used by the game. Future updates will separate the audio into separate music and sfx subdirectories.

### `data`
This folder contains the definitions for the data-driven aspects of the game. Among these are help messages, data logs, items, and recipes.
These can be easily customized without hard-coding values. The currently unused `cancer_routine.toml` will eventually define which routines
hostile enemy drones are allowed to use.

### `rtn`
This folder contains routine files written in the project's assembly language. These files are imported into the game as needed,
using the same compiler as the in-game routines. This system allows players to write routines in a separate IDE aside from the in-game
editor, which might allow for a Visual Studio plugin as a future project. These routines will also be used by hostile enemy drones,
and accordingly granted to the players as rewards for defeating them.

### `saves`
This folder contains save files which can be loaded by the game's boot menu. Unfortunately, as the game is updated and reformatted frequently,
old save files are unlikely to be compatible in newer updates. Each save file contains a serialized form of the main `GameState` struct,
as well as a header storing name, playtime, and other such information.

### `src`
This folder contains all the code for the actual gamestate, world interactions, and rendering.

#### `audio.rs`
This file defines the game's interactions with the audio manager. Its functions `play_music` and `play_sfx` allow the game to
queue up audio files by filename from the `audio` folder.

#### `boot.rs`
This file defines the game's boot menu. 

#### `cancer.rs`
This file defines various objects used by hostile enemy drones. Specifically, it contains functions for randomly generating
routines used by defective enemy drones, and spawning enemy drones into the game world. 
In the future, this file will be expanded to define the complex behavior of the cancer drones.

#### `display.rs`
This file defines numerous structs and functions used by the sidebar rendering system. Among these are 
the `ScreenComponent` family, which define various strings of text and interactions that can appear in the sidebar, 
and the `ScreenBuilder` trait, which is implemented in `screens.rs` to build various sidebar displays.

There are currently three versions of `ScreenComponent`:
- `Static`, containing text of a certain color
- `Selectable`, which is the same as static, but can be selected by the cursor to perform a function
- `Editable`, which is currently unused, but will eventually allow the player to edit names or definitions in the menu

This file used to contain more functionality, but its responsibilities were gradually divided among 
`terminal.rs`, `title.rs`, and `screens.rs`. The now unused `insert_cursor` function was used to insert the `'|'` character into
spans based on an index, but has since been replaced by the compiler-backed `parse_for_screens` in `parser.rs` to support text highlighting.

#### `drone.rs`
This file defines the `Drone` struct, as well as the `Direction` and `Rotation` enums. 

#### `error.rs`
This file defines the overarching `Error` enum, which contains the compiler errors as variants, and several other game errors.
This type is used as a catch-all whenever a function returns `Result<T, Error>`, to allow error propagation. Unlike the compile errors,
which will likely appear as a result of in-game programming mistakes, many of the variants of `Error` are actual game errors
that are the result of a bug. However, variants also exist for drones that run out of memory, battery, or try to make an invalid movement.

#### `event.rs`
This file defines the `Event` struct and the `MessageLines` wrapper. Events are queued by the game and stored with an activation tick; 
each game tick, the game checks how many events activate, and processes them one at a time. The `MessageLines` wrapper contains a list of
lines, which are themselves lists of colored text spans. These are assembled by the sidebar to form displays. Notably, these are also the
data structures defined by data logs in `logs.toml`, and using a data log will queue a corresponding `ShowMessage` event.

Currently, only three event types exist:
- `ShowMessage`, which causes a `MessageLines` struct to be displayed in the message window of your terminal
- `RevealMap`, which progressively reveals an entire chunk
- `PlayMusic`, which plays a music track

Events can be queued by using items, encountering certain structures, or through any other means. Notably, the intro sequence is comprised
entirely of a large event queue, which plays one event at a time. In the future, more event types will be added as needed.

#### `gamestate.rs`
This file defines the `GameState` struct and the game tick function.

#### `item.rs`
This file defines the entire item and item component system.

#### `main.rs`
The entry point to the program. It just calls `boot::boot()`.

#### `preset.amc`
This file is an "Antibody Mind Command" file, which is a batch file used by the command terminal. 
It can be imported using the command `load preset.amc` in game, which will run each line of the file in sequence.
Specifically, `preset.amc` contains many of the commands I need for debug purposes, so I don't need to
type them all out each time. You can make your own `.amc` files, or share them with others, to automate the game's terminal.

#### `recipe.rs`
This file defines item recipe trees.

#### `room.rs`
This file defines the procedural room generation used by the current game world.

#### `screens.rs`
This file defines the numerous different screen builders used by the sidebar renderer.

#### `serialize.rs`
This file defines the serialization functions used by the save system and file parsers.

#### `terminal.rs`
This file defines the main display loop, processes keyboard input, renders the world, and runs the actual gamestate ticking function.

#### `title.rs`
This file defines the title screen.

#### `world.rs`
This file defines the `World` struct, as well as the chunk position system.

### `lang`
This folder contains the parser, interpreter, and executor for the game's assembly language and command prompt.

## `command.rs`
This file defines all the possible commands and their executions.

## `error.rs`
This file defines the possible compile errors.

## `expression.rs`
This file defines all the possible expressions and how they evaluate.

## `help.rs`
This file defines how help messages are attributed and defined.

## `instruction.rs`
This file defines all the possible drone instructions and their executions.

## `lexer.rs`
This file defines the tokenizer, as well as all the language's keywords.

## `parser.rs`
This file defines the parser, which turns tokens into instructions, expressions, and commands.

## `routine.rs`
This file defines the `Routine` struct, and several supporting functions.

## `variable.rs`
This file defines variables and drone memory.
