Fredrik H. Thorsteinson \
12/08/2026 \
CS F301

# Antibody Mind: A drone swarm assembly programming game
A few months ago, I was trying to make a game in Unity. 
I ended up writing over 10,000 lines of C# code that ran in a separate thread, and sent periodic updates to Unity to render.
The only reason I was using Unity in the first place was for 3D graphics, which were hidden behind bedrock layers of game engine I didn't need.
After my shaders became too complex for Unity to handle, and I couldn't take it anymore,
I decided I would never do graphics again.

Antibody mind is a currently-under-development terminal-based assembly programming game, 
where the player is tasked with controlling and automating a fleet of processor-like drones.
Players must use the drones' small memories and limited world access to assemble crafting components,
defend their base, and explore the procedurally-generated environment, all through the use of subroutines.

The game has enticing lore, and a unique vibe with its characters and environment.
To what God do these ancient artifical soldiers pray? What caused the cancer that now infests this land?
Find out in a future build of the game. 

## How to play
`antibodymind.exe` is a runnable build of the game. Feel free to playtest it.
To run it, just double click the file.
 
If you're on mac or linux, or the exe doesn't work, run `cargo r` from this folder in the terminal to make rust do it.
Given you have rust installed of course.

When you run the exe, the game will open to the boot menu. The `start` command will load a new game with the recommended config.
An intro will play, concluded by a brief list of commands to try.
Players are intended to familiarize themselves with these commands, before finding more in data logs.

You will start with four drones (those U shapes on the top left). You address these drones as `drone 0`, `drone 1`, `drone 2`, and `drone 3`.
Ignore the red `V` drone called `drone X0`. It is a hostile enemy drone, which currently does not have an order set.

If you want, try the command `load preset.amc` to load my set of pre-made routines. You can look at those for examples.

Use the command `new routine` to create and start editing a routine. 
I recommend gathering and using all the data logs in the room, which will tell you more instructions to try.

Some more keybinds that arent explained:
- Shift + Esc will return to the boot menu. Remember to save first with `save <filename>`!
- Shift + Space will recall previously entered commands.

For a successful result, getting a drone to gather up all items in your starting room, or loop picking up and moving items, is a good goal.
A working function call stack and signal communcation interface are stretch goals.

Read the files in the `rtn` folder for some language examples.

## Limitations and plans
The game is currently in its Alpha stage, where new features and improvements are added constantly.
The full language parser, interpreter, and executor are currently implemented, as well as the early crafting,
exploring, and defending game loops. The game also features a customized graphics engine, audio, and save functionality.
The assembly language and interpreter (the assignment) is fully implemented and robust.
Although many systems are in-progress, the game is polished and debugged.

Many more recipes, items, interactions, and systems are planned with a solid roadmap.
The next update will feature procedurally generated encounters, dungeons, and more environments to explore.

AI was used in a few places, including specific procedural generation functions and some of the title screen animation.

## File summaries
Listed below are the project's directories and files, each accompanied by an explanation of function and development.
You dont have to read it if its too long.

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
This file defines the game's boot menu. The boot menu is the first thing the program runs, by calling `boot::boot()`. 
This first loads the title screen, and after any key is pressed, loads the boot menu. The menu contains state for configuring a new game, 
and has a slimmed down version of the terminal from `terminal.rs` to allow starting a new game or loading a save file.
After a game is created or loaded, it hands control over to `terminal.rs` to begin running the actual game.

This file also contains definitions for `BootCommand`, which executes starting, loading, and configuring settings from the terminal.
There is also the `new_state` function for defining a new `GameState` with default help and drone positions.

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

This file used to contain more functionality, but its duties were gradually divided among `terminal.rs`, `title.rs`, and `screens.rs`.

#### `drone.rs`
This file defines the `Drone` struct, as well as the `Direction` and `Rotation` enums.
There are multiple functions for manipulating a `Direction` with respect to a `Rotation` or `Position`,
which are used both by drones and world state. 

Each drone contains the following data:
- `id`, a unique id
- `pos`, its world position
- `origin`, an optional starting position for movements
- `wait_end`, an optional end tick for waiting
- `direction`, its direction
- `flags`, a packed u8 of flags, including is_paused and is_cancer
- `order`, its current order or routine
- `variables`, its memory stacks
- `battery`, its battery
- `health`, its health
- `held_item`, an optional held itemstack
- `casting_signal`, an optional signal sent each tick
- `upgrades`, a Vec of drone upgrades

This file contains many functions for manipulating drones, including battery, flags, routines, upgrades, damage, and signals.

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
In addition, it defines the `Registry`, which initializes the definitions in the `data` folder. 
The gamestate also implements many functions for world manipulation, such as: retrieval of drones, routines, and global variables; editing routines; ticking, spawning, and moving drones; manipulating signals, and more.

The gamestate contains the following data:
- The `Registry`, containing item/recipe/log definitions
- The `World`, containing the tile chunks and items
- Camera and cursor position
- Current game tick
- Event queue
- Drones map, containing all drone data
- Signals map
- Routines map, containing all routines
- Editing routine, for the IDE
- Global variables and macros
- Graphics, tool use, and other tile events
- Drone error alerts

The gamestate tick function, called each tick to update the world, executes as follows:
- Increase current game tick
- Tick all tiles
- Tick all drones, from the smallest id to the largest
    - Each drone evaluates its current order, and executes it
    - If there is an error, the drone sends an error alert
- Tick all items
- Clean up

#### `item.rs`
This file defines the entire item and item component system.
Item definitions are contained in the `Registry`, and each item stack has only an id and count.
Each item also has a number of attributes, such as weapon damage or battery charge, and these attributes define use and tick interactions.

For example, the `item.toml` file defines the item `snips`, as well as its `Tool` attribute. 
When this file is loaded into the `Registry`, all itemstacks with the id `snips` will have the `Tool` property when used.

This file also defines the `ItemPool`, which is used to structure randomly selected items.
Each item pool has a number of entries and a random chance, and the `query` function will select one randomly. 
Item pools are used by the random generation for littering items on the ground, and will eventually be used by certain recipes.

#### `main.rs`
The entry point to the program. It just calls `boot::boot()`.

#### `preset.amc`
This file is an "Antibody Mind Command" file, which is a batch file used by the command terminal. 
It can be imported using the command `load preset.amc` in game, which will run each line of the file in sequence.
Specifically, `preset.amc` contains many of the commands I need for debug purposes, so I don't need to
type them all out each time. You can make your own `.amc` files, or share them with others, to automate the game's terminal.

#### `recipe.rs`
This file defines item recipe trees. Similar to items, recipes are defined in the `recipe.toml` file in `data`.
A recipe consists of a series of recipe steps. Each step has required inputs, such as the use of a tool or item, and an output, 
which can either be a final result, or moving on to the next step.
Recipes are structured in this way to allow for branching recipes in the future, as well as customizable inputs (e.g. timed or periodic tool use).

The recipe system will expand in the future as more items and crafting chains are added.

#### `room.rs`
This file defines the procedural room generation used by the current game world.
The procedural generation is seeded, and hashes each chunk's position with the seed to get its random room dimensions.
Then, the algorithm hashes neighboring chunk positions together to get a shared hallway connection between them. 
Finally, item pools are used to randomly spread items around the floor.

Currently, this room generation is the only "biome" used by the game. In the future, more "biomes" will be added, with different generation styles and features.
Additionally, the next step in development will be to populate the world with randomly generated structures, dungeons, and encounters.
This also includes randomly spawning bands of hostile enemy drones, which currently can not be encountered outside of debug mode.

This file was developed with the help of AI for specific hashing problems.

#### `screens.rs`
This file defines the numerous different screen builders used by the sidebar renderer.
The sidebar renderer draws the various menus on the right side of the screen by building them up one span of text at a time.
Each color, selection, line, and piece of text is handwritten into these screen builders.
Screen builders can also show dynamic information, such as current drone orders and help text.

Screen builders also handle the IDE, which allows the player to write routines within the program.
Quality of life for this tool will be integrated as playtesting continues.
This screen works by continuously parsing each line using the parser's `parse_for_screens` function, and displaying the colored text.

#### `serialize.rs`
This file defines the serialization functions used by the save system and registry.
This system uses the `serde` crate to serialize and deserialize toml and binary files.
The registry loads toml files into `SaveVec` structs, which are generic for various data types.
The `save_game` and `load_game` function combine the gamestate and header together, and serialize/deserialize to binary files.

Routine files and command files are notably not covered by serde serialization, as they are handled by the language parser.

#### `terminal.rs`
This file defines the main display loop, processes keyboard input, renders the world, and runs the actual gamestate ticking function. I use `ratatui` as my rendering backend, which repeatedly draws the screen from scratch every frame. It buffers everything and only draws changes, so it still runs very fast in a terminal environment.

Several structs are involved for rendering the game. 
The `UiState` keeps track of command history and input, displayed message, and selected window.
The `SidebarState` keeps track of the current screenbuilder and cursor position.
The `Camera` keeps track of the camera and world cursor positions (which can be separated).

Each frame, the following events occur:
- If the time since previous frame is greater than one tick, update the `GameState`
- Build the sidebar screen
- Process player input based on screen and ui state
- Draw one frame to the screen

Processing input is split based on which screen you have selected.
When selecting the world and command prompt, the arrows will move your camera and characters will be typed as a command.
When selecting the sidebar, the arrows will move your cursor and characters are only typed when editing a routine.
After processing all inputs, the camera position is updated based on its previous state.
The camera's position is actually updated based on an `Expr` function, so it can do the same targeting logic as drones, read global variables, and be updated from the terminal.

To render the world, the camera's bounds are calculated, and each tile is iterated over.
If the tile is not revealed, a simple `~` character will be drawn. Otherwise, it will run the `get_symbol` function to determine the character and color of each tile.
This can be overriden by the graphics queue in the `GameState`, which is used by some item interactions to draw to the screen (e.g. explosions).
Otherwise, it will draw a wall, item, or drone on that tile.
If there are signals present on that tile, it will also set its background.

#### `title.rs`
This file defines the title screen. It has customizable colors and text.

AI was used to give me a shimmer effect tutorial.
The text is also from a font.

#### `world.rs`
This file defines the `World` struct, as well as the chunk position system.
The world contains a series of chunks, each one containing a list of tiles.
World position is converted to relative chunk position through modulo, and used to index a chunk's tile. 
Currently, a tile can either be ground, wall, or unloaded, although the enum allows for more options in the future.

Revealed tiles are also stored in chunks. A chunk is either fully revealed, or partially revealed, with known tiles compressed as a string of signed integers.
A positive integer represents a line of known tiles, and a negative integer is a line of unknown tiles.
This is a highly efficient compression system, but leads to complicated splicing when updating.

The world also contains the item map, so the items can be loaded and unloaded with chunks.
A chunk is only saved to your save file when an item or wall is interacted with. 
Otherwise, it is rebuilt by the procedural generation each time it is loaded.

### `lang`
This folder contains the parser, interpreter, and executor for the game's assembly language and command prompt.

#### `command.rs`
This file defines all the possible commands and their executions. 
The boot menu uses its own kind of command called a `BootCommand`, so these are only runnable in the in-game terminal. 
Notably, they are executed upon a gamestate instead of by the gamestate, unlike instructions.
Each command must output a string result, which is then printed to the in-game console.
There are many commands, so here are the highlights:
- `OrderDrone` and `AssignDrone`: give a drone an instruction or routine. For `OrderDrone`, it actually tells the parser to parse the operand as an instruction instead of an expression.
- `MemSetDrone` and family: alter a drone's memory without needing to change its instruction.
- `Eval`: evaluates an operand and prints it
- `Pause`/`Unpause`: pauses or unpauses a drone for debugging
- `NewRoutine`: creates and starts editing a new routine
- `Help`: takes a keyword as an operand, and tries to take you there in the sidebar
- `Macro`: Looks up a command macro by name and runs it with your operands. 
Only runs command macros, which can be created by the `MakeMacro` command.

This file also defines the aforementioned command and routine file parsing functions. Both are typically accessed with the `Load` command.
The `command_batch` function will load a file and execute all commands.
The `load_routine` function will parse and load a routine file.

#### `error.rs`
This file defines the possible compile errors.
The types of errors are `ParseError`, for errors with parsing and tokenizing, 
`RuntimeError`, for errors encountered by the drones at runtime,
`ContextError`, a type of runtime error related to execution context,
and `LookupError`, a type of runtime error related to invalid id fetches.
Most notable is `Throw`, an error intentionally created by the `throw` instruction, for being handled in the same way as other errors.

#### `expression.rs`
This file defines all the possible expressions and how they evaluate.
The language uses duck-typing, and a tagged enum contains all the expression types.
When evaluating, each expression becomes an `EvalExpr`, which represents an evaluated primitive.
These evaluated expressions are then further transformed into actual rust types with the `Expect` trait. This is where runtime type errors actually occur.

After being parsed, the interpreter will raise a `ParseError` when a certain expression can NEVER be of a certain type.
The interpreter determines this from the `can_be` function in `Expr`. 

The language also technically supports infix binary operators, as well as prefix unary operators.
For example, writing `-5` will become the expression `UnOp(5, Op::Neg)`.
However, the infix binary operators greedily consume the next expression in sequence, as if parenthesis always surround the right hand side.
This means that the very normal expression `var counter + var number` will not add the values from the counter and number variables as one would assume.
Instead, it evaluates as `var (counter + var number)`, which tries to concatenate the string `"counter"` with the value stored in number.
Fixing this would involve attaching a priority to every single expression keyword.
Instead, I intentionally left this in, requiring players to instead use the keyword syntax `add var counter var number` for binary ops, in line with all other language expressions. Infix operators are still in the game if you work around them (e.g. `1 + var counter`). 

Each expression is evaluated alongside an `EvalContext` struct. This struct stores its executing camera, position, drone, routine, and variables if applicable.
Certain expressions that rely on these will raise a `ContextError` if they are not there.
For example, the `DirectionExpr::Relative` expression requires a drone's current direction, and thus, will error when run by the terminal. 
Macros also make use of this context for args. 
In theory, an entire routine can be run with macro args, acting as function parameters, but I intentionally blocked this feature in-game (it's more fun this way).

Most instructions require an expression to be evaluated all the way down to its final value.
But some instructions, like storing to a variable, can store lazily evaluated `Expr::Expr` expressions. 
These instructions only evaluate the top level of an expression, characterized by the separate `evaluate_expr` and `evaluate_expr_raw` functions.
These are the same, except that `evaluate_expr` will keep evaluating nested expressions until it gets a pure value.

There are many kinds of expressions, beyond just the simple literals, as most keywords create a unique expression to represent it for evaluation.
Here are some highlights:

- Literals (e.g. `Bool`, `Number`, `String`)
- `Direction`, `Rotation`, and `Position`: handled with sub-enums for clarity.
Direction includes world directions, such as `North` or `East`, and relative directions, such as `Forward` or `Right`.
Rotation includes `Clockwise` and `Widdershins`, which are equivalent to the relative directions `Left` and `Right`.
Position includes the cursor position (`Cursor`), a raw coordinate (`Position`), a certain distance away in a direction (`Direction`), and the position of another drone (`Target`).
- `UnOp` and `BinOp`: described above, an operator applied to some operands. Includes math, logical, and comparison operations.
- `Any` and `None`: used wherever the operand doesn't matter
- `Variable`: Evaluates to the value stored in this variable in a drone memory. Can also be a global. The operand must be a string.
These can also be chained, as in `var var foo`, to treat the string stored at foo as an address.
- `Arg`: For a macro, evaluates to the argument of the operand index (e.g. `arg 2`)
- `Macro`: Evaluates a variable as if it was a macro! Meaning, anything can be a macro if it contains `Arg` as an operand.
- `Line`, `Label`, and `Routine`: Destinations for the `Jump` instruction.
- `Recv`: Returns true if a certain signal is present at the drone's position
- `Signal`: Returns the highest strength signal at the drone's position
- `Expr`: Nests the following expression lazily. For example, `expr 1 + var counter`, when stored in the variable `func`, will evaluate the nested expression every time you call `var func`.
- `Inst`: parses the following as an instruction. Used with the `Do` instruction to dynamically run instructions.

#### `help.rs`
This file defines how help messages are attributed and defined, by the `Registry` and sidebar screens.
This file also defines how data logs are displayed and viewed in the sidebar.

#### `instruction.rs`
This file defines all the possible drone instructions and their executions.
Instructions can only be executed by drones, and will evaluate their expression operands before each execution.

There are many instructions in the game. Here are the highlights:
- `NoOp`: do nothing for a cycle
- `Halt`: immediately stop all execution. Internally, sets a drone's order to `None`.
- `Throw`: throw an error with the given string
- `Jump`: switch the current routine line, or current routine if necessary.
- `If`: skips the next line if the condition evaluates to false.
- `Wait`: waits the given number of ticks
- `Do`: does the evaluated instruction
- `Push`: pushes a value to a variable stack
- `Pop`: pops a value from a variable stack. NOT an expression; use `var` to read the top of a stack. Frees if there is only one value in the stack
- `Set`: sets the top value of a variable stack
- `Free`: deletes an entire variable stack
- `Send`: sends a signal with the given value
- `Pickup`: picks up the given item, if present
- `Use` and `Drop`: uses or drops the drone's held item
- `Charge`: shares a drone's charge with its adjacent neighbors
- `Turn`: faces a direction
- `Move`: moves to a position. Blocks until it has reached the destination
- `Step`: moves one step towards a destination

#### `lexer.rs`
This file defines the tokenizer, as well as all the language's keywords.
All the keywords are defined in one very large enum, and are converted from strings by the tokenizer.

The tokenizer works by repeatedly trimming leading whitespace, and parsing one whole token.
It does this until there are no characters left to parse, one line at a time.
There are no idents; all words that are not keywords are tokenized as strings, and strings can be explicitly defined with `"` to include whitespace.

The `TokenSpace` enum is used for tokenizing and highlighting to tell the lexer which strings are valid keywords. 
The keywords will then be parsed and highlighted appropriately, where they otherwise would just be strings.

Each token is spanned, keeping track of its original start and end points. 
Expressions and instructions do not use this information, so its only for highlighting and parse errors.

#### `parser.rs`
This file defines the parser, which turns tokens into instructions, expressions, and commands.
The parser consists of many different parse functions, which match on a keyword and recursively parse operands.
The `parse_command`, `parse_expression`, and `parse_instruction` functions each take a "peekable iterator", which lets some parsing functions sometimes look ahead one token before consuming it.
Parsing a whole command or instruction also includes error handling for empty instructions and extra tokens.

The `parse_for_screens` function takes a line and tokenspace and converts it into displayable, colored text. 
It does this by first parsing the line according to its tokenspace, keeping track of any error spans, and then looping through each character and coloring it according to its span.
If requested, the function will also insert a cursor character `'|'` at a given index.
This function is used basically everywhere the player writes text, including the terminal and routine editor.

Some notable parser highlights:
- The `parse_routine_line` command also parses the `label` pseudo-instruction
- If an expression can never be a required type, it will error
- The `macro` keyword always consumes every expression that follows it as args, meaning it must be the last expression
- Prefix unary and infix binary operators are parsed, but don't quite work in the way you would expect
- The `parse_expr` function takes a string input to display in error messages when an operand is missing

#### `routine.rs`
This file defines the `Routine` struct, and several supporting functions.
Routines store a list of instructions, as well as label index pairs.
A drone running a routine keeps track of which line it is on, and loads the instruction from that routine. When it has completed an instruction, it moves to the next line.
If there is no line left, the drone will halt.

Drones can also jump to labels within a routine, defined as `label foo` pseudo-instructions.
The index of the labeled instruction is stored in the routine's label list, and a `Label` expression keeps track of its origin routine when stored.

Routines also store their original plaintext, to save it and edit it from the sidebar screen.
When you edit a routine, the plaintext is copied to the editing field of `GameState`. After you finish editing, the editing text is copied back to the routine's plaintext.
After a plaintext is updated, the routine runs its `update_from_plaintext` function to parse and rebuild its list of instructions. 
If there is a `ParseError`, the routine will store it, and any drones attempting to run it will error. You will have to edit the routine and fix this error to continue.

Routines loaded from routine files are created the same way, with the file making up a routine's plaintext. The routine then updates from this plaintext like normal.

#### `variable.rs`
This file defines variables and drone memory.
Memory is stored as a bunch of stacks, where each stack has its own string variable name.
These stacks can store any `EvalExpr`, the top value of which can be retrieved with the `var` expression.
This includes nested `Expr` expressions, which can be quite large. Therefore, drones are limited to a certain number of memory slots instead of a fixed memory size.

The `GameState` also stores a memory struct, which represents read-only globals. These can be accessed with the `global` instruction.