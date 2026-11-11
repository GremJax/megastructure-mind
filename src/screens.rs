use ratatui::{style::Style, text::Span};

use crate::{display::{self, *}, drone::{self, Drone, DroneId, DroneOrder}, error::Error, gamestate::{ErrorAlert, GameState}, item::ItemId, lang::{expression::{Expr, PositionExpr}, help::{DataLogId, HelpEntry, HelpId}, lexer::{self, STYLE_COMMAND, STYLE_ERROR, STYLE_ITEM, STYLE_JUMP, STYLE_OPERATOR, STYLE_PRIMITIVE, STYLE_RECIPE, STYLE_SIGNAL, STYLE_VAR, STYLE_WORLD}, parser, routine::{Routine, RoutineId}}, recipe::{RecipeId, RecipeInput, RecipeOutput, RecipeStep, RecipeStepResult}, terminal::Camera, world::Tile};

macro_rules! span {
    ($content:expr) => {
        span!($content, Style::new())
    };
    ($content:expr, $style:expr) => {
        ScreenComponent::Static(StaticSpan::new($content, $style))
    };
    (select $content:expr, $style:expr, $sfn:expr) => {
        ScreenComponent::Selectable(SelectableSpan::new($content, $style.underlined(), $style.reversed(), Box::new($sfn)))
    }
}

macro_rules! set_screen {
    ($builder:expr) => {
        move |_,_,sb| { 
            sb.set_screen_builder(Box::new($builder));
            Ok(())
        }
    }
}

pub fn back_button() -> ScreenComponent {
    span!(
        select format!("Back"), 
        Style::new(),
        move |_,_,sb| {
            sb.screen.pop();
            Ok(())
        }
    )
}

pub fn spans_to_components<'a>(spans: Vec<Span<'a>>) -> Vec<ScreenComponent> {
    spans.into_iter().map(|s| s.into()).collect()
}

pub struct RoutineEditBuilder {
    id: RoutineId
}
impl ScreenBuilder for RoutineEditBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, crate::error::Error> {
        let mut lines = Vec::new();
        let id = self.id;

        lines.push(vec![span!(select format!{"Confirm"}, STYLE_COMMAND, move |_,gs,sb| {
            gs.confirm_editing_routine()?;
            sb.screen.pop();
            sb.set_screen_builder(Box::new(routine(id)));
            Ok(())
        }),
        span!(format!(" ")),
        span!(select format!{"Cancel"}, STYLE_ERROR, move |_,gs,sb| {
            gs.finish_editing_routine();
            sb.screen.pop();
            sb.set_screen_builder(Box::new(routine(id)));
            Ok(())
        })]);
        lines.push(vec![]);

        let mut errors = Vec::new();

        let mut i = 0usize;
        for line_idx in 0..gs.edit_routine_lines.lines().len() {
            let line = gs.edit_routine_lines.lines()[line_idx].clone();
            let cursor = gs.edit_routine_lines.cursor().0 == line_idx;

            // Error
            let parsed = match parser::parse_routine_line(line.clone()) {
                Ok(p) => p,
                Err(e) => {
                    let mut span = vec![Span::styled(line.clone(), STYLE_ERROR)];
                
                    if cursor {
                        display::insert_cursor(&mut span, gs.edit_routine_lines.cursor().1);
                    }

                    span.insert(0, Span::styled(format!("{i} "), STYLE_ERROR));
                    errors.push((i, e));
                    i += 1;

                    lines.push(spans_to_components(span));
                    continue
                }
            };
            let mut line = lexer::line(line.clone(), lexer::TokenSpace::Routine);
            if cursor {
                display::insert_cursor(&mut line, gs.edit_routine_lines.cursor().1);
            }
            let mut line = spans_to_components(line);

            // Insert line numbers
            match parsed {
                parser::ParsedRoutineLine::Inst(_) => {
                    line.insert(0, span!(format!("{i} ")));
                    i += 1;
                }
                parser::ParsedRoutineLine::Empty => {
                    line.insert(0, span!(format!("  ")));
                }
                _ => {}
            }

            lines.push(line);
        }

        lines.push(vec![]);
        if errors.is_empty() {
            lines.push(vec![span!(format!("No errors."), STYLE_ERROR)]);
        } else {
            lines.push(vec![span!(format!("ERRORS:"), STYLE_ERROR)]);
            for (i, error) in errors {
                lines.push(vec![span!(format!("{i}: {error}"), STYLE_ERROR)]);
            }
        }

        let screen = Screen { title: format!("Edit routine {id}"), lines };
        Ok(screen)
    }
}
pub fn routine_edit(id: RoutineId) -> impl ScreenBuilder {
    RoutineEditBuilder{ id }
}

pub struct RoutineBuilder {
    id: RoutineId
}
impl ScreenBuilder for RoutineBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        let id = self.id;

        lines.push(vec![back_button(),
        span!(format!(" ")),
        span!(select format!{"Edit"}, STYLE_COMMAND, move |_,gs,sb| {
            gs.start_editing_routine(id)?;
            sb.screen.pop();
            sb.set_screen_builder(Box::new(routine_edit(id)));
            Ok(())
        })]);
        lines.push(vec![]);

        let routine = gs.get_routine(id)?;
        let plaintext = &routine.plaintext;

        if plaintext.is_empty() {
            lines.push(vec![span!(format!("--"))]);
        }

        let mut errors = Vec::new();

        let mut i = 0usize;
        for line in plaintext {
            
            // Error
            let parsed = match parser::parse_routine_line(line.clone()) {
                Ok(p) => p,
                Err(e) => {
                    lines.push(vec![span!(format!("{i}"), STYLE_ERROR), span!(format!("  {line}"), STYLE_ERROR)]);
                    errors.push((i, e));
                    i += 1;
                    continue
                }
            };
            let line = lexer::line(line.clone(), lexer::TokenSpace::Routine);
            let mut line: Vec<ScreenComponent> = line.into_iter().map(|s| s.into()).collect();

            // Insert line numbers
            match parsed {
                parser::ParsedRoutineLine::Inst(_) => {
                    line.insert(0, span!(format!("{i} ")));
                    i += 1;
                }
                parser::ParsedRoutineLine::Empty => {
                    line.insert(0, span!(format!("  ")))
                }
                _ => {}
            }

            lines.push(line);
        }

        lines.push(vec![]);
        if errors.is_empty() {
            lines.push(vec![span!(format!("No errors."), STYLE_ERROR)]);
        } else {
            lines.push(vec![span!(format!("ERRORS:"), STYLE_ERROR)]);
            for (i, error) in errors {
                lines.push(vec![span!(format!("{i}: {error}"), STYLE_ERROR)]);
            }
        }

        let screen = Screen { title: format!("Routine {id}"), lines };
        Ok(screen)
    }
}
pub fn routine(id: RoutineId) -> impl ScreenBuilder {
    RoutineBuilder{ id }
}

pub struct DroneBuilder {
    id: DroneId
}
impl ScreenBuilder for DroneBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        let drone = gs.get_drone(self.id)?;

        lines.push(vec![ span!(format!("Position: {}", drone.pos)) ]);
        // lines.push(vec![ span!(format!("Origin: {}", drone.origin.as_ref().unwrap_or(&drone.pos))) ]);
        lines.push(vec![ span!(format!("Facing: {}", drone.direction)) ]);
        lines.push(vec![ span!(format!("Battery: {}", drone.battery)) ]);
        lines.push(vec![ span!(format!("Health: {}", drone.health)) ]);
        if drone.check_flag(drone::FLAG_PAUSED) {
            lines.push(vec![ span!(format!("PAUSED")) ]);
        }

        if let Some(item) = &drone.held_item {
            let id = item.id.clone();
            let holding = format!("Holding: {} ", item.count);
            let item = span!(select id.clone(), STYLE_ITEM, set_screen!(self::item(id.clone())));
            lines.push(vec![ span!(holding), item ]);
        }
        lines.push(vec![]);

        // Memory
        lines.push(vec![ span!(format!("Memory ({}/{}):", drone.variables.total_len(), 256), STYLE_VAR) ]);
        for stack in &drone.variables.stacks {
            let name = span!(format!("- {}: ", stack.name), STYLE_VAR);
            let mut line = vec![ name ];
            let mut stack_lines = vec![];

            for expr in stack.stack.iter().rev() {
                let value = lexer::line(format!("{}", expr), lexer::TokenSpace::Command);
                let value = spans_to_components(value);
                
                if line.len() == 1 {
                    line.extend(value);
                } else {
                    // Stack
                    let mut line = vec![span!(format!("  - "))];
                    line.extend(value);
                    stack_lines.push(line)
                }
            }

            lines.push(line);
            for line in stack_lines {
                lines.push(line)
            }
        }
        lines.push(vec![]);
        
        // Error
        if let Some(error) = gs.errors.iter().find(|e| e.id == self.id) {
            lines.push(vec![ span!(format!("Error:"), STYLE_ERROR) ]);
            lines.push(vec![ span!(format!("{}", error.error), STYLE_ERROR) ]);
            lines.push(vec![]);
        }
        
        // Order
        lines.push(vec![ span!(format!("Order:"), STYLE_JUMP) ]);
        match &drone.order {
            DroneOrder::None => {
                lines.push(vec![ span!(format!("None")) ]);
            }
            DroneOrder::Order(inst) => {
                lines.push(vec![ span!(format!("{inst}")) ]);
            }
            DroneOrder::Routine{routine, line} => {
                let routine = routine.clone();
                lines.push(vec![span!(select format!("Routine {routine}"), STYLE_JUMP, set_screen!(self::routine(routine.clone())))]);

                let rtn = gs.get_routine(routine)?;
                let mut i = 0usize;
                for line_txt in &rtn.plaintext {
                    let cursor = if i == *line { ">" } else { " " };
                    
                    // Error
                    let parsed = match parser::parse_routine_line(line_txt.clone()) {
                        Ok(p) => p,
                        Err(_) => {
                            lines.push(vec![span!(format!("{i}"), STYLE_ERROR), span!(format!("{cursor}  {line}"), STYLE_ERROR)]);
                            i += 1;
                            continue
                        }
                    };
                    let line = lexer::line(line_txt.clone(), lexer::TokenSpace::Routine);
                    let mut line: Vec<ScreenComponent> = line.into_iter().map(|s| s.into()).collect();

                    // Insert line numbers
                    match parsed {
                        parser::ParsedRoutineLine::Inst(_) => {
                            line.insert(0, span!(format!("{cursor}{i} ")));
                            i += 1;
                        }
                        parser::ParsedRoutineLine::Empty => {
                            line.insert(0, span!(format!("   ")))
                        }
                        _ => {}
                    }

                    lines.push(line);
                }
            }
        }
        

        let screen = Screen { title: format!("Drone {}", self.id), lines };
        Ok(screen)
    }
}
pub fn drone(id: DroneId) -> impl ScreenBuilder {
    DroneBuilder{ id }
}

pub struct RecipeBuilder {
    id: RecipeId
}
impl ScreenBuilder for RecipeBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        let recipe = gs.registry.recipe(&self.id)?;
        let mut step_num = 0;
        for step in &recipe.steps {
            match step {
                RecipeStep::Inputs{inputs, result} => {
                    lines.push(vec![span!(format!("Step {step_num}:"))]);
                    
                    for input in inputs {
                        match input {
                            RecipeInput::Item{id, count, ..} => {
                                let id = id.clone();
                                let item = span!(select id.clone(), STYLE_ITEM, set_screen!(self::item(id.clone())));
                                lines.push(vec![span!(format!("- {count} ")), item]);
                            },
                            RecipeInput::Tool{id} => {
                                let id = id.clone();
                                let item = span!(select id.clone(), STYLE_ITEM, set_screen!(self::item(id.clone())));
                                lines.push(vec![span!(format!("- use ")), item]);
                            },
                        }
                    }
                    lines.push(vec![]);

                    match result {
                        RecipeStepResult::NextStep => {},
                        RecipeStepResult::Outputs(outputs) => {
                            lines.push(vec![span!(format!("Result:"))]);
                            for RecipeOutput{ id, count, ..} in outputs {
                                let id = id.clone();
                                let item = span!(select id.clone(), STYLE_ITEM, set_screen!(self::item(id.clone())));
                                lines.push(vec![span!(format!("- {count} ")), item]);
                            }
                        }
                        RecipeStepResult::Drone => {
                            lines.push(vec![span!(format!("Result:"))]);
                            lines.push(vec![span!(format!("Drone"), STYLE_SIGNAL)]);
                        },
                    }
                }
                _ => todo!(),
            }
            step_num += 1;
        }

        let screen = Screen { title: format!("Recipe '{}'", self.id), lines };
        Ok(screen)
    }
}
pub fn recipe(id: RecipeId) -> impl ScreenBuilder {
    RecipeBuilder{ id }
}

pub struct ItemBuilder {
    id: ItemId
}
impl ScreenBuilder for ItemBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        lines.push(vec![back_button()]);

        let item = gs.registry.item(&self.id)?;

        let (icon, color) = item.icon();
        lines.push(vec![span!(format!("{icon}"), color)]);

        for attribute in &item.default_attributes {
            lines.push(vec![span!(format!("{attribute:?}"))]);
        }

        if gs.known_help.iter().find(|h| matches!(h, HelpId::Item(item) if *item == self.id)).is_some() {
            // Help
            let help = gs.registry.get_help(&HelpId::Item(item.name.clone()))?;
            lines.push(vec![span!(help.help.clone())]);

            // Recipes
            let mut uses = Vec::new();
            let mut outputs = Vec::new();
            for help in &gs.known_help {
                let HelpId::Recipe(recipe) = help else { continue };
                let recipe = gs.registry.recipe(recipe)?;
                if recipe.uses(&item.name) { 
                    uses.push(recipe.name.clone());
                }
                if recipe.outputs(&item.name) { 
                    outputs.push(recipe.name.clone());
                }
            }
            
            if !uses.is_empty() {
                lines.push(vec![span!(format!("Used in: "), STYLE_RECIPE)]);
                for recipe in uses {
                    let indent = span!(format!("- "));
                    let recipe = span!(select recipe.clone(), STYLE_RECIPE, set_screen!(self::recipe(recipe.clone())));
                    lines.push(vec![indent, recipe]);
                }
            }
            if !outputs.is_empty() {
                lines.push(vec![span!(format!("Created by: "), STYLE_RECIPE)]);
                for recipe in outputs {
                    let indent = span!(format!("- "));
                    let recipe = span!(select recipe.clone(), STYLE_RECIPE, set_screen!(self::recipe(recipe.clone())));
                    lines.push(vec![indent, recipe]);
                }
            }

        } else {
            lines.push(vec![span!(format!("You don't know much about this item."))]);
        }

        let screen = Screen { title: format!("Item '{}'", item.name), lines };
        Ok(screen)
    }
}
pub fn item(id: ItemId) -> impl ScreenBuilder {
    ItemBuilder{ id }
}

pub struct HelpCommandsBuilder;
impl ScreenBuilder for HelpCommandsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Command(kw) = help else { continue };
            let HelpEntry{ usage, help, .. } = gs.registry.get_help(help)?;
            let entry = format!("- {usage}: {help}");
            lines.push(vec![span!(entry, kw.color())]);
        }

        let screen = Screen { title: format!("Commands Help"), lines };
        Ok(screen)
    }
}

pub struct HelpInstructionsBuilder;
impl ScreenBuilder for HelpInstructionsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Instruction(kw) = help else { continue };
            let HelpEntry{ usage, help, .. } = gs.registry.get_help(help)?;
            let entry = format!("- {usage}: {help}");
            lines.push(vec![span!(entry, kw.color())]);
        }

        let screen = Screen { title: format!("Instructions Help"), lines };
        Ok(screen)
    }
}

pub struct HelpExpressionsBuilder;
impl ScreenBuilder for HelpExpressionsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Expression(kw) = help else { continue };
            let HelpEntry{ usage, help, .. } = gs.registry.get_help(help)?;
            let entry = format!("- {usage}: {help}");
            lines.push(vec![span!(entry, kw.color())]);
        }

        let screen = Screen { title: format!("Expressions Help"), lines };
        Ok(screen)
    }
}

pub struct HelpItemsBuilder;
impl ScreenBuilder for HelpItemsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Item(item) = help else { continue };
            let item = gs.registry.item(item)?;
            let (icon, color) = item.icon();
            let id = item.name.clone();
            let indent = span!(format!("- "));
            let icon = span!(format!("{icon} "), color.clone());
            let entry = span!(select format!("{id}"), color, set_screen!(self::item(id.clone())));
            lines.push(vec![indent, icon, entry]);
        }

        let screen = Screen { title: format!("Known Items"), lines };
        Ok(screen)
    }
}

pub struct HelpRecipesBuilder;
impl ScreenBuilder for HelpRecipesBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Recipe(recipe) = help else { continue };
            let recipe = gs.registry.recipe(recipe)?;
            let id = recipe.name.clone();
            let indent = span!(format!("- "));
            let entry = span!(select format!("{id}"), STYLE_RECIPE, set_screen!(self::recipe(id.clone())));
            lines.push(vec![indent, entry]);
        }

        let screen = Screen { title: format!("Recipes Help"), lines };
        Ok(screen)
    }
}

pub struct HelpLogsBuilder;
impl ScreenBuilder for HelpLogsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        for help in &gs.known_help {
            let HelpId::Log(id) = help else { continue };
            let id = id.clone();
            let indent = span!(format!("- "));
            let entry = span!(select format!("{id}"), STYLE_VAR, set_screen!(self::log(id.clone())));
            lines.push(vec![indent, entry]);
        }

        let screen = Screen { title: format!("Found Logs"), lines };
        Ok(screen)
    }
}

pub struct HelpBuilder;
impl ScreenBuilder for HelpBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);

        lines.push(vec![span![select format!("Commands"), STYLE_COMMAND, set_screen!(HelpCommandsBuilder)]]);
        lines.push(vec![span![select format!("Instructions"), STYLE_JUMP, set_screen!(HelpInstructionsBuilder)]]);
        lines.push(vec![span![select format!("Expressions"), STYLE_WORLD, set_screen!(HelpExpressionsBuilder)]]);
        lines.push(vec![span![select format!("Items"), STYLE_ITEM, set_screen!(HelpItemsBuilder)]]);
        lines.push(vec![span![select format!("Recipes"), STYLE_RECIPE, set_screen!(HelpRecipesBuilder)]]);
        lines.push(vec![span![select format!("Logs"), STYLE_VAR, set_screen!(HelpLogsBuilder)]]);

        let screen = Screen { title: format!("Help"), lines };
        Ok(screen)
    }
}
pub fn help() -> impl ScreenBuilder {
    HelpBuilder
}

pub struct LogBuilder {
    id: DataLogId
}
impl ScreenBuilder for LogBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();
        lines.push(vec![back_button()]);
        lines.push(vec![]);
        
        let log = gs.registry.log(&self.id)?;
        for raw_line in &log.message.lines {
            let mut line = Vec::new();
            for span in raw_line {
                line.push(span!(span.text.clone(), span.style))
            }
            lines.push(line);
        }

        let screen = Screen { title: format!("Data Log '{}'", self.id), lines };
        Ok(screen)
    }
}
pub fn log(id: DataLogId) -> impl ScreenBuilder {
    LogBuilder{ id }
}

pub struct GlobalsBuilder;
impl ScreenBuilder for GlobalsBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        lines.push(vec![back_button()]);

        for stack in &gs.globals.stacks {
            
            let name = &stack.name;
            let value = stack.get().unwrap();

            let indent = format!("- ");
            let colon = format!(": ");

            //let editable_name = span!(edit name, STYLE_VAR, STYLE_VAR.reversed(), );
            //let value_editable = span!(edit value, STYLE_COMMAND, STYLE_COMMAND.reversed(), );
            
            let value = lexer::line(format!("{value}"), lexer::TokenSpace::Command);
            let value = spans_to_components(value);

            let mut line = vec![ 
                span!(indent, STYLE_VAR), 
                span!(format!("{name}"), STYLE_VAR), 
                span!(colon, STYLE_VAR),
            ];
            line.extend(value);
            lines.push(line);
        }

        let screen = Screen { title: format!("Globals"), lines };
        Ok(screen)
    }
}
pub fn globals() -> impl ScreenBuilder {
    GlobalsBuilder
}


pub struct MacrosBuilder;
impl ScreenBuilder for MacrosBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        lines.push(vec![back_button()]);

        for (name, cmd) in &gs.macros {

            let indent = format!("- ");
            let colon = format!(": ");

            //let editable_name = span!(edit name, STYLE_VAR, STYLE_VAR.reversed(), );
            //let value_editable = span!(edit value, STYLE_COMMAND, STYLE_COMMAND.reversed(), );
            let cmd = lexer::line(format!("{cmd}"), lexer::TokenSpace::Command);
            let cmd = spans_to_components(cmd);

            let mut line = vec![ 
                span!(indent, STYLE_VAR), 
                span!(format!("{name}"), STYLE_VAR), 
                span!(colon, STYLE_VAR),
            ];
            line.extend(cmd);
            lines.push(line);
        }

        let screen = Screen { title: format!("Macros"), lines };
        Ok(screen)
    }
}

pub struct RoutinesBuilder;
impl ScreenBuilder for RoutinesBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        lines.push(vec![back_button()]);

        let mut routines: Vec<&Routine> = gs.routines.values().collect();
        routines.sort_by(|d1, d2| d1.id.cmp(&d2.id));

        for routine in routines {
            let id = routine.id;

            let preview = routine.plaintext.first().map(|s| {
                if s.chars().count() > 15 {
                    let first: String = s.chars().take(12).collect();
                    first + "..."
                } else {
                    s.clone()
                }
            }).unwrap_or("No lines".into());

            let indent = format!("- ");
            let name = format!("Routine {id}");
            let entry = format!(": {preview}");

            let selectable = span!(select name, STYLE_JUMP, set_screen!(self::routine(id)));

            lines.push(vec![ span!(indent, STYLE_JUMP), selectable, span!(entry, STYLE_JUMP) ]);
        }

        let screen = Screen { title: format!("Routines"), lines };
        Ok(screen)
    }
}
pub fn routines() -> impl ScreenBuilder {
    RoutinesBuilder
}

pub struct DronesBuilder;
impl ScreenBuilder for DronesBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        lines.push(vec![back_button()]);

        let mut drones: Vec<&Drone> = gs.drones.values().collect();
        drones.sort_by(|d1, d2| d1.id.cmp(&d2.id));

        for drone in drones {
            let id = drone.id;
            let pos = &drone.pos;

            let indent = format!("- ");
            let name = format!("Drone {id}");
            let pos = format!(": {}", pos);

            let selectable = span!(select name, STYLE_WORLD, set_screen!(self::drone(id)));
            let mut line = vec![ span!(indent, STYLE_WORLD), selectable, span!(pos, STYLE_WORLD) ];

            if let Some(item) = &drone.held_item {
                let entry = format!(", item: ");
                let id = item.id.clone();
                let selectable = span!(select format!("{}",id.clone()), STYLE_ITEM, set_screen!(self::item(id.clone())));
                line.extend([span!(entry, STYLE_WORLD), selectable])
            }

            lines.push(line);
        }

        let screen = Screen { title: format!("Drones"), lines };
        Ok(screen)
    }
}
pub fn drones() -> impl ScreenBuilder {
    DronesBuilder
}

pub struct DataBuilder;
impl ScreenBuilder for DataBuilder {
    fn build(&self, gs: &GameState, sb: &SidebarState, cam: &Camera) -> Result<Screen, Error> {
        let mut lines = Vec::new();

        // Coordinate data
        lines.push(vec![ span!(format!("Pos: ({}, {})", cam.cursor.x, cam.cursor.y)) ]);
        
        let chunk_pos = crate::world::world_to_chunk(&cam.cursor);
        lines.push(vec![ span!(format!("Chunk: ({}, {})", chunk_pos.x, chunk_pos.y)) ]);
        
        let tile = gs.get_tile_type(&cam.cursor);
        lines.push(vec![ span!(format!("Tile: {tile}")) ]);

        lines.push(vec![ span!(format!("Cursor: {}", gs.cursor_target)) ]);
        lines.push(vec![ span!(format!("Cam: {}", gs.camera_target)) ]);

        lines.push(vec![]);

        // Items
        if gs.world.is_tile_known(&cam.cursor) && *gs.world.get_tile(&cam.cursor) == Tile::Ground {
            if let Some(items) = gs.world.chunks.items.get(&cam.cursor) {
                lines.push(vec![ span!(format!("Items"), STYLE_ITEM) ]);

                for stack in &items.items {
                    let Ok(item) = gs.registry.item(&stack.id) else { continue };

                    let (icon, color) = item.icon();
                    let icon = span!(format!("{icon} "), color);

                    let indent = format!("- ");
                    let name = format!("{}", item.name);
                    let entry = format!(": {}", stack.count);
                    let item_id = stack.id.clone();

                    let selectable = span!(select name, STYLE_ITEM, set_screen!(self::item(item_id.clone())));

                    lines.push(vec![ span!(indent, STYLE_ITEM), icon, selectable, span!(entry, STYLE_ITEM) ]);
                }

                lines.push(vec![]);
            }
        }

        // Drones
        lines.push(vec![ span!(select format!("Drones"), STYLE_WORLD, set_screen!(drones())) ]);

        if gs.world.is_tile_known(&cam.cursor) && let Some(drones) = gs.pos_to_drone.get(&cam.cursor) {
            let mut drones: Vec<&DroneId> = drones.iter().collect();
            drones.sort();

            for id in drones {
                let drone = gs.get_drone(*id)?;
                let drone_id = *id;

                let indent = format!("- ");
                let name = format!("Drone {}", id);

                let selectable = span!(select name, STYLE_WORLD, move |_,gs,sb| {
                    gs.cursor_target = Expr::Position(PositionExpr::Target(Box::new(Expr::Drone(Box::new(Expr::Number(drone_id as i32))))));
                    sb.set_screen_builder(Box::new(self::drone(drone_id)));
                    Ok(())
                });

                let mut line = vec![ span!(indent, STYLE_WORLD), selectable ];

                if let Some(item) = &drone.held_item {
                    let entry = format!(", item: ");
                    let id = item.id.clone();
                    let selectable = span!(select format!("{}",id.clone()), STYLE_ITEM, set_screen!(self::item(id.clone())));
                    line.extend([span!(entry, STYLE_WORLD), selectable])
                }

                lines.push(line);
            }
        }
        lines.push(vec![]);

        // Links
        if !gs.globals.stacks.is_empty() {
            lines.push(vec![ 
                span!(select format!("Globals"), STYLE_VAR, set_screen!(globals()))
            ]);
            lines.push(vec![]);
        }
        
        if !gs.macros.is_empty() {
            lines.push(vec![ 
                span!(select format!("Macros"), STYLE_COMMAND, set_screen!(MacrosBuilder))
            ]);
            lines.push(vec![]);
        }

        if !gs.routines.is_empty() {
            lines.push(vec![ 
                span!(select format!("Routines"), STYLE_JUMP, set_screen!(routines()))
            ]);
            lines.push(vec![]);
        }

        lines.push(vec![ 
            span!(select format!("Help"), STYLE_COMMAND, set_screen!(help()))
        ]);
        lines.push(vec![]);

        // Errors
        if !gs.errors.is_empty() {
            lines.push(vec![ span!(format!("Errors"), STYLE_ERROR) ]);
            for ErrorAlert{ id, error } in &gs.errors {
                let id = *id;
                let indent = format!("- ");
                let id_str = format!("Drone {id}");
                let entry = format!(": {error}");
                
                let selectable = span!(select id_str, STYLE_ERROR, move |_,gs,sb| {
                    gs.cursor_target = Expr::Position(PositionExpr::Target(Box::new(Expr::Drone(Box::new(Expr::Number(id as i32))))));
                    sb.set_screen_builder(Box::new(self::drone(id)));
                    Ok(())
                });

                lines.push(vec![ span!(indent, STYLE_ERROR), selectable, span!(entry, STYLE_ERROR) ]);
            }
            lines.push(vec![]);
        }

        let screen = Screen { title: format!("Data"), lines };
        Ok(screen)
    }
}
pub fn data() -> impl ScreenBuilder {
    DataBuilder
}