//! Validation and layout support for linker scripts in the Wasm backend.

use crate::error::Context as _;
use crate::error::Result;
use crate::glob_match::compile_glob_pattern;
use crate::input_data::FileId;
use crate::input_data::InputLinkerScript;
use crate::linker_script::AssertCommand;
use crate::linker_script::Command;
use crate::linker_script::ContentsCommand;
use crate::linker_script::Expression;
use crate::linker_script::LinkerScript;
use crate::linker_script::Matcher;
use crate::linker_script::Section;
use crate::linker_script::SectionAttributes;
use crate::linker_script::SectionCommand;
use crate::linker_script::SectionSort;
use crate::linker_script::Sections;
use crate::symbol::UnversionedSymbolName;
use crate::symbol_db::SymbolDb;
use crate::wasm::Wasm;
use crate::wasm::WasmDataSegmentLayout;
use crate::wasm::WasmObjectLayoutInput;
use crate::wasm::WasmScriptSection;
use crate::wasm::WasmSymbolKind;
use hashbrown::HashMap;
use hashbrown::HashSet;
use std::path::Path;

fn unsupported(path: &Path, construct: &str) -> crate::error::Error {
    crate::error!(
        "Wasm linker script `{}`: {} is not supported",
        path.display(),
        construct
    )
}

pub(crate) fn validate(script: &LinkerScript<'_>, path: &Path) -> Result {
    let mut section_names = HashSet::new();
    let mut symbol_names = HashSet::new();

    for command in &script.commands {
        validate_command(command, path, &mut section_names, &mut symbol_names)?;
    }

    Ok(())
}

fn validate_command(
    command: &Command<'_>,
    path: &Path,
    section_names: &mut HashSet<Vec<u8>>,
    symbol_names: &mut HashSet<Vec<u8>>,
) -> Result {
    match command {
        Command::Sections(sections) => {
            validate_sections(sections, path, section_names, symbol_names)
        }
        Command::SymbolDefinition { name, value } => {
            validate_symbol_name(name, path, symbol_names)?;
            validate_expression(value, path)
        }
        Command::SetLocation(location) => validate_expression(&location.address, path),
        Command::Assert(assert_command) => validate_expression(&assert_command.expression, path),
        Command::Arg(_) | Command::Group(_) | Command::AsNeeded(_) => {
            Err(unsupported(path, "input files in linker scripts"))
        }
        Command::Ignored => Err(unsupported(path, "OUTPUT_ARCH")),
        Command::Entry(_) => Err(unsupported(path, "ENTRY")),
        Command::Version(_) => Err(unsupported(path, "VERSION")),
        Command::Provide(provide) => Err(unsupported(
            path,
            if provide.hidden {
                "PROVIDE_HIDDEN"
            } else {
                "PROVIDE"
            },
        )),
        Command::Memory(_) => Err(unsupported(path, "MEMORY")),
        Command::Phdrs(_) => Err(unsupported(path, "PHDRS")),
        Command::OutputFormat(_) => Err(unsupported(path, "OUTPUT_FORMAT")),
        Command::Unsupported(construct) => Err(unsupported(path, construct)),
    }
}

fn validate_sections(
    sections: &Sections<'_>,
    path: &Path,
    section_names: &mut HashSet<Vec<u8>>,
    symbol_names: &mut HashSet<Vec<u8>>,
) -> Result {
    for command in &sections.commands {
        match command {
            SectionCommand::Section(section) => {
                validate_section(section, path, section_names, symbol_names)?;
            }
            SectionCommand::SymbolAssignment(assignment) => {
                validate_symbol_name(assignment.name, path, symbol_names)?;
                validate_expression(&assignment.expr, path)?;
            }
            SectionCommand::SetLocation(location) => validate_expression(&location.address, path)?,
            SectionCommand::Assert(assert_command) => {
                validate_expression(&assert_command.expression, path)?;
            }
            SectionCommand::Provide(provide) => {
                return Err(unsupported(
                    path,
                    if provide.hidden {
                        "PROVIDE_HIDDEN"
                    } else {
                        "PROVIDE"
                    },
                ));
            }
        }
    }
    Ok(())
}

fn validate_section(
    section: &Section<'_>,
    path: &Path,
    section_names: &mut HashSet<Vec<u8>>,
    symbol_names: &mut HashSet<Vec<u8>>,
) -> Result {
    validate_name(section.output_section_name, path, "output section name")?;

    let is_discard = section.output_section_name == b"/DISCARD/";
    if !is_discard && !section_names.insert(section.output_section_name.to_vec()) {
        return Err(crate::error!(
            "Wasm linker script `{}`: output section `{}` is defined more than once",
            path.display(),
            String::from_utf8_lossy(section.output_section_name)
        ));
    }

    if !section.phdrs.is_empty() {
        return Err(unsupported(path, "output section program headers"));
    }
    if section.region.is_some() {
        return Err(unsupported(path, "region placement"));
    }
    if section.fill.is_some() {
        return Err(unsupported(path, "FILL"));
    }
    if section.attributes.is_some() {
        let construct = match section.attributes {
            Some(SectionAttributes::Noload) => "section attribute (NOLOAD)",
            Some(SectionAttributes::Readonly) => "section attribute (READONLY)",
            Some(SectionAttributes::Dsect) => "section attribute (DSECT)",
            Some(SectionAttributes::Copy) => "section attribute (COPY)",
            Some(SectionAttributes::Info) => "section attribute (INFO)",
            Some(SectionAttributes::Overlay) => "section attribute (OVERLAY)",
            None => unreachable!(),
        };
        return Err(unsupported(path, construct));
    }

    if let Some(alignment) = &section.alignment {
        validate_expression(alignment, path)?;
    }
    if let Some(start) = &section.start_address_expression {
        validate_expression(start, path)?;
    }
    if let Some(at) = &section.at_address {
        validate_expression(at, path)?;
    }

    for command in &section.commands {
        match command {
            ContentsCommand::Matcher(matcher) => {
                if is_discard && matcher.must_keep {
                    return Err(unsupported(path, "KEEP inside /DISCARD/"));
                }
                validate_matcher(matcher, path)?;
            }
            ContentsCommand::SymbolAssignment(assignment) => {
                if is_discard {
                    return Err(unsupported(path, "symbol assignment inside /DISCARD/"));
                }
                validate_symbol_name(assignment.name, path, symbol_names)?;
                validate_expression(&assignment.expr, path)?;
            }
            ContentsCommand::Provide(provide) => {
                return Err(unsupported(
                    path,
                    if provide.hidden {
                        "PROVIDE_HIDDEN"
                    } else {
                        "PROVIDE"
                    },
                ));
            }
            ContentsCommand::SetLocation(location) => {
                if is_discard {
                    return Err(unsupported(path, "location counter inside /DISCARD/"));
                }
                validate_expression(&location.address, path)?;
            }
            ContentsCommand::Constructors => return Err(unsupported(path, "CONSTRUCTORS")),
            ContentsCommand::Assert(assert_command) => {
                if is_discard {
                    return Err(unsupported(path, "ASSERT inside /DISCARD/"));
                }
                validate_expression(&assert_command.expression, path)?;
            }
            ContentsCommand::Unsupported(construct) => return Err(unsupported(path, construct)),
        }
    }

    Ok(())
}

fn validate_matcher(matcher: &Matcher<'_>, path: &Path) -> Result {
    if matcher.input_file_pattern.is_some() {
        return Err(unsupported(path, "input file patterns in linker scripts"));
    }
    for pattern in &matcher.input_section_name_patterns {
        validate_name(pattern.name, path, "input section pattern")?;
        compile_glob_pattern(pattern.name).map_err(|error| {
            crate::error!(
                "Wasm linker script `{}`: invalid input section pattern `{}`: {}",
                path.display(),
                String::from_utf8_lossy(pattern.name),
                error
            )
        })?;
        if pattern.sort == SectionSort::ByAlignment {
            return Err(unsupported(path, "SORT_BY_ALIGNMENT"));
        }
    }
    Ok(())
}

fn validate_symbol_name(name: &[u8], path: &Path, symbol_names: &mut HashSet<Vec<u8>>) -> Result {
    validate_name(name, path, "symbol name")?;
    if !symbol_names.insert(name.to_vec()) {
        return Err(crate::error!(
            "Wasm linker script `{}`: symbol `{}` is assigned more than once",
            path.display(),
            String::from_utf8_lossy(name)
        ));
    }
    Ok(())
}

fn validate_name(name: &[u8], path: &Path, what: &str) -> Result {
    if name.is_empty() {
        return Err(crate::error!(
            "Wasm linker script `{}`: empty {}",
            path.display(),
            what
        ));
    }
    if std::str::from_utf8(name).is_err() {
        return Err(crate::error!(
            "Wasm linker script `{}`: {} is not valid UTF-8",
            path.display(),
            what
        ));
    }
    Ok(())
}

fn validate_expression(expression: &Expression<'_>, path: &Path) -> Result {
    match expression {
        Expression::Number(_) | Expression::LocationCounter => Ok(()),
        Expression::Symbol(name) | Expression::Addr(name) => {
            validate_name(name, path, "symbol or section name")
        }
        Expression::Add(lhs, rhs)
        | Expression::Subtract(lhs, rhs)
        | Expression::Multiply(lhs, rhs)
        | Expression::Divide(lhs, rhs)
        | Expression::Modulo(lhs, rhs)
        | Expression::LessThan(lhs, rhs)
        | Expression::GreaterThan(lhs, rhs)
        | Expression::LessEqual(lhs, rhs)
        | Expression::GreaterEqual(lhs, rhs)
        | Expression::Equal(lhs, rhs)
        | Expression::NotEqual(lhs, rhs)
        | Expression::BitwiseAnd(lhs, rhs)
        | Expression::BitwiseOr(lhs, rhs)
        | Expression::BitwiseXor(lhs, rhs)
        | Expression::LeftShift(lhs, rhs)
        | Expression::RightShift(lhs, rhs)
        | Expression::LogicalAnd(lhs, rhs)
        | Expression::LogicalOr(lhs, rhs) => {
            validate_expression(lhs, path)?;
            validate_expression(rhs, path)
        }
        Expression::Align(align, expression) => {
            validate_expression(align, path)?;
            if let Some(expression) = expression {
                validate_expression(expression, path)?;
            }
            Ok(())
        }
        Expression::LogicalNot(expression)
        | Expression::BitwiseNot(expression)
        | Expression::Negate(expression) => validate_expression(expression, path),
        Expression::Ternary(condition, if_true, if_false) => {
            validate_expression(condition, path)?;
            validate_expression(if_true, path)?;
            validate_expression(if_false, path)
        }
        Expression::Sizeof(_) => Err(unsupported(path, "SIZEOF")),
        Expression::Alignof(_) => Err(unsupported(path, "ALIGNOF")),
        Expression::Origin(_) => Err(unsupported(path, "ORIGIN")),
        Expression::Length(_) => Err(unsupported(path, "LENGTH")),
        Expression::Loadaddr(_) => Err(unsupported(path, "LOADADDR")),
        Expression::Min(_, _) => Err(unsupported(path, "MIN")),
        Expression::Max(_, _) => Err(unsupported(path, "MAX")),
        Expression::SegmentStart(_, _) => Err(unsupported(path, "SEGMENT_START")),
        Expression::SizeofHeaders => Err(unsupported(path, "SIZEOF_HEADERS")),
        Expression::Defined(_) => Err(unsupported(path, "DEFINED")),
        Expression::Assert(_) => Err(unsupported(path, "ASSERT in an expression")),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum MatchDisposition {
    Discard,
    Place { must_keep: bool },
}

/// First script-order matcher matching an input data segment name.
pub(crate) fn first_match_disposition(
    script: &LinkerScript<'_>,
    section_name: &str,
) -> Option<MatchDisposition> {
    for command in &script.commands {
        let Command::Sections(sections) = command else {
            continue;
        };
        for section_command in &sections.commands {
            let SectionCommand::Section(section) = section_command else {
                continue;
            };
            let is_discard = section.output_section_name == b"/DISCARD/";
            for content in &section.commands {
                let ContentsCommand::Matcher(matcher) = content else {
                    continue;
                };
                if matcher.input_file_pattern.is_some() {
                    continue;
                }
                for pattern in &matcher.input_section_name_patterns {
                    let Ok(compiled) = compile_glob_pattern(pattern.name) else {
                        continue;
                    };
                    if compiled.matches(section_name) {
                        return Some(if is_discard {
                            MatchDisposition::Discard
                        } else {
                            MatchDisposition::Place {
                                must_keep: matcher.must_keep,
                            }
                        });
                    }
                }
            }
        }
    }
    None
}

#[derive(Debug, Clone)]
struct SegmentSpec {
    object_index: usize,
    layout_index: usize,
    original_index: u32,
    name: String,
    file_display: String,
    alignment: u64,
    size: u64,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct SegmentPlacement {
    object_index: usize,
    layout_index: usize,
    vma: u64,
    lma: u64,
    section_index: u32,
    order: u32,
}

pub(crate) struct WasmScriptPlacement {
    pub(crate) symbols_by_name: HashMap<Vec<u8>, u64>,
    pub(crate) max_lma_end: u64,
    pub(crate) sections: Vec<WasmScriptSection>,
}

struct PlaceOutcome {
    symbols_by_name: HashMap<Vec<u8>, u64>,
    max_lma_end: u64,
    placements: Vec<SegmentPlacement>,
    sections: Vec<WasmScriptSection>,
}

#[derive(Debug, Clone, Copy)]
struct SectionLayout {
    vma_start: u64,
}

struct ScriptPlacer<'a, F> {
    path: &'a Path,
    script_bytes: &'a [u8],
    declared_symbols: HashSet<Vec<u8>>,
    symbols: HashMap<Vec<u8>, u64>,
    sections: HashMap<Vec<u8>, SectionLayout>,
    current_vma: u64,
    placed_vma: HashMap<(usize, u32), u64>,
    placements: Vec<SegmentPlacement>,
    next_order: u32,
    output_sections: Vec<WasmScriptSection>,
    max_lma_end: u64,
    remaining: Vec<Option<SegmentSpec>>,
    is_64: bool,
    object_resolver: F,
}

pub(crate) fn plan_data_placement<'data>(
    script: &InputLinkerScript<'data>,
    layout_inputs: &[WasmObjectLayoutInput<'data>],
    object_data_layouts: &mut [Vec<WasmDataSegmentLayout<'data>>],
    symbol_db: &SymbolDb<'data, Wasm>,
    file_id_to_index: &HashMap<FileId, usize>,
    is_64: bool,
) -> Result<WasmScriptPlacement> {
    let mut specs = Vec::new();
    for (object_index, (input, layouts)) in layout_inputs
        .iter()
        .zip(object_data_layouts.iter())
        .enumerate()
    {
        let file_display = symbol_db.file(input.file_id).to_string();
        for (layout_index, layout) in layouts.iter().enumerate() {
            let original_index = layout.segment_index;
            let Some(info) = input.segment_infos.get(original_index as usize) else {
                return Err(crate::error!(
                    "Wasm data segment {} in `{}` has no section name and cannot be matched by a linker script",
                    original_index,
                    file_display
                ));
            };
            specs.push(SegmentSpec {
                object_index,
                layout_index,
                original_index,
                name: info.name.to_owned(),
                file_display: file_display.clone(),
                alignment: info.alignment.value(),
                size: layout.data.len() as u64,
            });
        }
    }

    let path = script.input_file.filename;
    let resolver = |placed: &HashMap<(usize, u32), u64>, name: &[u8]| -> Result<u64> {
        let Some(symbol_id) = symbol_db.get_unversioned(&UnversionedSymbolName::prehashed(name))
        else {
            return Err(undefined_symbol(path, name));
        };
        let def_id = symbol_db.definition(symbol_id);
        let def_file_id = symbol_db.file_id_for_symbol(def_id);
        let Some(&object_index) = file_id_to_index.get(&def_file_id) else {
            return Err(undefined_symbol(path, name));
        };
        let input = &layout_inputs[object_index];
        let symbol_offset = def_id.to_offset(input.symbol_id_range);
        let Some(symbol) = input.symbols.get(symbol_offset) else {
            return Err(undefined_symbol(path, name));
        };
        if symbol.is_undefined() {
            return Err(undefined_symbol(path, name));
        }
        if symbol.kind != WasmSymbolKind::Data {
            return Err(crate::error!(
                "Wasm linker script `{}`: symbol `{}` is not a data symbol",
                path.display(),
                String::from_utf8_lossy(name)
            ));
        }
        let Some(&segment_vma) = placed.get(&(object_index, symbol.index)) else {
            return Err(crate::error!(
                "Wasm linker script `{}`: symbol `{}` refers to data that has not been placed yet",
                path.display(),
                String::from_utf8_lossy(name)
            ));
        };
        segment_vma
            .checked_add(u64::from(symbol.offset))
            .ok_or_else(|| {
                crate::error!(
                    "Wasm linker script `{}`: address overflow for symbol `{}`",
                    path.display(),
                    String::from_utf8_lossy(name)
                )
            })
    };

    let outcome = place_with_specs(
        &script.script,
        path,
        script.script_bytes,
        specs,
        is_64,
        resolver,
    )?;

    let mut placed_layouts = HashSet::new();
    for placement in &outcome.placements {
        placed_layouts.insert((placement.object_index, placement.layout_index));
        let layout = &mut object_data_layouts[placement.object_index][placement.layout_index];
        layout.output_memory_offset = placement.lma;
        layout.output_memory_vma = placement.vma;
        layout.script_section_index = Some(placement.section_index);
        layout.script_order = placement.order;
        layout.encoded_output_size = crate::wasm::output_data_segment_encoded_size(
            layout.data.len(),
            placement.lma,
            layout.output_memory_index,
            is_64,
            layout.passive,
        )?;
    }

    // `/DISCARD/` segments were consumed without a placement; remove them from the output.
    for (object_index, layouts) in object_data_layouts.iter_mut().enumerate() {
        let old_layouts = std::mem::take(layouts);
        *layouts = old_layouts
            .into_iter()
            .enumerate()
            .filter_map(|(layout_index, layout)| {
                placed_layouts
                    .contains(&(object_index, layout_index))
                    .then_some(layout)
            })
            .collect();
    }

    Ok(WasmScriptPlacement {
        symbols_by_name: outcome.symbols_by_name,
        max_lma_end: outcome.max_lma_end,
        sections: outcome.sections,
    })
}

fn undefined_symbol(path: &Path, name: &[u8]) -> crate::error::Error {
    crate::error!(
        "Wasm linker script `{}`: undefined symbol `{}`",
        path.display(),
        String::from_utf8_lossy(name)
    )
}

fn collect_declared_symbols(script: &LinkerScript<'_>) -> HashSet<Vec<u8>> {
    let mut names = HashSet::new();
    for command in &script.commands {
        match command {
            Command::SymbolDefinition { name, .. } => {
                names.insert(name.to_vec());
            }
            Command::Sections(sections) => {
                for section_command in &sections.commands {
                    match section_command {
                        SectionCommand::SymbolAssignment(assignment) => {
                            names.insert(assignment.name.to_vec());
                        }
                        SectionCommand::Section(section) => {
                            for content in &section.commands {
                                if let ContentsCommand::SymbolAssignment(assignment) = content {
                                    names.insert(assignment.name.to_vec());
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    names
}

fn place_with_specs<F>(
    script: &LinkerScript<'_>,
    path: &Path,
    script_bytes: &[u8],
    specs: Vec<SegmentSpec>,
    is_64: bool,
    object_resolver: F,
) -> Result<PlaceOutcome>
where
    F: FnMut(&HashMap<(usize, u32), u64>, &[u8]) -> Result<u64>,
{
    let declared_symbols = collect_declared_symbols(script);
    let remaining = specs.into_iter().map(Some).collect();
    let mut placer = ScriptPlacer {
        path,
        script_bytes,
        declared_symbols,
        symbols: HashMap::new(),
        sections: HashMap::new(),
        current_vma: 0,
        placed_vma: HashMap::new(),
        placements: Vec::new(),
        next_order: 0,
        output_sections: Vec::new(),
        max_lma_end: 0,
        remaining,
        is_64,
        object_resolver,
    };

    for command in &script.commands {
        placer.process_top_command(command)?;
    }

    if let Some(spec) = placer.remaining.iter().flatten().next() {
        return Err(crate::error!(
            "Wasm data segment `{}` in `{}` is not placed by the linker script",
            spec.name,
            spec.file_display
        ));
    }

    Ok(PlaceOutcome {
        symbols_by_name: placer.symbols,
        max_lma_end: placer.max_lma_end,
        placements: placer.placements,
        sections: placer.output_sections,
    })
}

impl<F> ScriptPlacer<'_, F>
where
    F: FnMut(&HashMap<(usize, u32), u64>, &[u8]) -> Result<u64>,
{
    fn process_top_command(&mut self, command: &Command<'_>) -> Result<()> {
        match command {
            Command::Sections(sections) => {
                for section_command in &sections.commands {
                    self.process_section_command(section_command)?;
                }
            }
            Command::SymbolDefinition { name, value } => {
                let value = self.eval(value)?;
                self.symbols.insert(name.to_vec(), value);
            }
            Command::SetLocation(location) => {
                self.current_vma = self.eval(&location.address)?;
            }
            Command::Assert(assert_command) => self.check_assert(assert_command)?,
            Command::Unsupported(construct) => {
                return Err(unsupported(self.path, construct));
            }
            _ => {
                return Err(unsupported(self.path, "this top-level command"));
            }
        }
        Ok(())
    }

    fn process_section_command(&mut self, command: &SectionCommand<'_>) -> Result<()> {
        match command {
            SectionCommand::Section(section) => self.process_section(section),
            SectionCommand::SetLocation(location) => {
                self.current_vma = self.eval(&location.address)?;
                Ok(())
            }
            SectionCommand::SymbolAssignment(assignment) => {
                let value = self.eval(&assignment.expr)?;
                self.symbols.insert(assignment.name.to_vec(), value);
                Ok(())
            }
            SectionCommand::Assert(assert_command) => self.check_assert(assert_command),
            SectionCommand::Provide(provide) => Err(unsupported(
                self.path,
                if provide.hidden {
                    "PROVIDE_HIDDEN"
                } else {
                    "PROVIDE"
                },
            )),
        }
    }

    fn process_section(&mut self, section: &Section<'_>) -> Result<()> {
        if section.output_section_name == b"/DISCARD/" {
            for command in &section.commands {
                match command {
                    ContentsCommand::Matcher(matcher) => self.apply_matcher(matcher, None)?,
                    ContentsCommand::Unsupported(construct) => {
                        return Err(unsupported(self.path, construct));
                    }
                    _ => {
                        return Err(unsupported(
                            self.path,
                            "unsupported command inside /DISCARD/",
                        ));
                    }
                }
            }
            return Ok(());
        }

        let mut vma_start = match &section.start_address_expression {
            Some(expression) => self.eval(expression)?,
            None => self.current_vma,
        };
        if let Some(alignment) = &section.alignment {
            let alignment = self.eval(alignment)?;
            vma_start = align_up(vma_start, alignment, self.path, "output section alignment")?;
        }
        self.current_vma = vma_start;
        let lma_start = match &section.at_address {
            Some(expression) => self.eval(expression)?,
            None => vma_start,
        };
        check_address(self.is_64, vma_start, self.path, "VMA")?;
        check_address(self.is_64, lma_start, self.path, "LMA")?;

        let section_name = section.output_section_name.to_vec();
        self.sections
            .insert(section_name.clone(), SectionLayout { vma_start });
        let placements_before = self.placements.len();
        let section_index = u32::try_from(self.output_sections.len())
            .context("Wasm linker script has too many output sections")?;

        for command in &section.commands {
            match command {
                ContentsCommand::Matcher(matcher) => {
                    self.apply_matcher(matcher, Some((vma_start, lma_start, section_index)))?;
                }
                ContentsCommand::SymbolAssignment(assignment) => {
                    let value = self.eval(&assignment.expr)?;
                    self.symbols.insert(assignment.name.to_vec(), value);
                }
                ContentsCommand::SetLocation(location) => {
                    let new_vma = self.eval(&location.address)?;
                    if new_vma < self.current_vma {
                        return Err(crate::error!(
                            "Wasm linker script `{}`: location counter moved backwards in output section `{}`",
                            self.path.display(),
                            String::from_utf8_lossy(&section_name)
                        ));
                    }
                    self.current_vma = new_vma;
                }
                ContentsCommand::Assert(assert_command) => self.check_assert(assert_command)?,
                ContentsCommand::Unsupported(construct) => {
                    return Err(unsupported(self.path, construct));
                }
                ContentsCommand::Provide(provide) => {
                    return Err(unsupported(
                        self.path,
                        if provide.hidden {
                            "PROVIDE_HIDDEN"
                        } else {
                            "PROVIDE"
                        },
                    ));
                }
                ContentsCommand::Constructors => {
                    return Err(unsupported(self.path, "CONSTRUCTORS"));
                }
            }
        }

        let vma_end = self.current_vma;
        let lma_end = lma_start
            .checked_add(vma_end.checked_sub(vma_start).ok_or_else(|| {
                crate::error!(
                    "Wasm linker script `{}`: location counter moved backwards in output section `{}`",
                    self.path.display(),
                    String::from_utf8_lossy(&section_name)
                )
            })?)
            .ok_or_else(|| {
                crate::error!(
                    "Wasm linker script `{}`: LMA overflow in output section `{}`",
                    self.path.display(),
                    String::from_utf8_lossy(&section_name)
                )
            })?;
        check_address(self.is_64, vma_end, self.path, "output section VMA end")?;
        check_address(self.is_64, lma_end, self.path, "output section LMA end")?;
        self.max_lma_end = self.max_lma_end.max(lma_end);
        self.output_sections.push(WasmScriptSection {
            vma: vma_start,
            lma: lma_start,
            size: vma_end - vma_start,
            segment_count: u32::try_from(self.placements.len() - placements_before)
                .context("Wasm linker script output section has too many data segments")?,
        });
        Ok(())
    }

    fn apply_matcher(
        &mut self,
        matcher: &Matcher<'_>,
        section: Option<(u64, u64, u32)>,
    ) -> Result<()> {
        if matcher.input_file_pattern.is_some() {
            return Err(unsupported(
                self.path,
                "input file patterns in linker scripts",
            ));
        }
        for pattern in &matcher.input_section_name_patterns {
            if pattern.sort == SectionSort::ByAlignment {
                return Err(unsupported(self.path, "SORT_BY_ALIGNMENT"));
            }
            let compiled = compile_glob_pattern(pattern.name).map_err(|error| {
                crate::error!(
                    "Wasm linker script `{}`: invalid input section pattern `{}`: {}",
                    self.path.display(),
                    String::from_utf8_lossy(pattern.name),
                    error
                )
            })?;
            let mut matches: Vec<usize> = self
                .remaining
                .iter()
                .enumerate()
                .filter_map(|(index, spec)| {
                    let spec = spec.as_ref()?;
                    compiled.matches(&spec.name).then_some(index)
                })
                .collect();
            if pattern.sort == SectionSort::ByName {
                matches.sort_by(|&a, &b| {
                    let a = self.remaining[a].as_ref().unwrap();
                    let b = self.remaining[b].as_ref().unwrap();
                    a.name.cmp(&b.name)
                });
            }
            for index in matches {
                let spec = self.remaining[index].take().unwrap();
                if let Some((section_vma_start, section_lma_start, section_index)) = section {
                    self.place_spec(&spec, section_vma_start, section_lma_start, section_index)?;
                }
            }
        }
        Ok(())
    }

    fn place_spec(
        &mut self,
        spec: &SegmentSpec,
        section_vma_start: u64,
        section_lma_start: u64,
        section_index: u32,
    ) -> Result<()> {
        let alignment = spec.alignment.max(1);
        let vma = align_up(
            self.current_vma,
            alignment,
            self.path,
            "data segment alignment",
        )?;
        let offset = vma.checked_sub(section_vma_start).ok_or_else(|| {
            crate::error!(
                "Wasm linker script `{}`: data segment `{}` was placed before its output section",
                self.path.display(),
                spec.name
            )
        })?;
        let lma = section_lma_start.checked_add(offset).ok_or_else(|| {
            crate::error!(
                "Wasm linker script `{}`: LMA overflow for data segment `{}`",
                self.path.display(),
                spec.name
            )
        })?;
        let vma_end = vma.checked_add(spec.size).ok_or_else(|| {
            crate::error!(
                "Wasm linker script `{}`: VMA overflow for data segment `{}`",
                self.path.display(),
                spec.name
            )
        })?;
        let lma_end = lma.checked_add(spec.size).ok_or_else(|| {
            crate::error!(
                "Wasm linker script `{}`: LMA overflow for data segment `{}`",
                self.path.display(),
                spec.name
            )
        })?;
        check_address(self.is_64, vma, self.path, "data segment VMA")?;
        check_address(self.is_64, lma, self.path, "data segment LMA")?;
        check_address(self.is_64, vma_end, self.path, "data segment VMA end")?;
        check_address(self.is_64, lma_end, self.path, "data segment LMA end")?;

        let order = self.next_order;
        self.next_order = self
            .next_order
            .checked_add(1)
            .context("Wasm linker script has too many placed data segments")?;
        self.placements.push(SegmentPlacement {
            object_index: spec.object_index,
            layout_index: spec.layout_index,
            vma,
            lma,
            section_index,
            order,
        });
        self.placed_vma
            .insert((spec.object_index, spec.original_index), vma);
        self.current_vma = vma_end;
        Ok(())
    }

    fn check_assert(&mut self, assert_command: &AssertCommand<'_>) -> Result<()> {
        if self.eval(&assert_command.expression)? == 0 {
            let line =
                crate::expression_eval::line_number(self.script_bytes, assert_command.remainder);
            return Err(crate::error!(
                "{}:{}: {}",
                self.path.display(),
                line,
                String::from_utf8_lossy(assert_command.message)
            ));
        }
        Ok(())
    }

    fn resolve_script_symbol(&mut self, name: &[u8]) -> Result<u64> {
        if let Some(&value) = self.symbols.get(name) {
            return Ok(value);
        }
        if self.declared_symbols.contains(name) {
            return Err(crate::error!(
                "Wasm linker script `{}`: symbol `{}` is used before its assignment",
                self.path.display(),
                String::from_utf8_lossy(name)
            ));
        }
        let Self {
            object_resolver,
            placed_vma,
            ..
        } = self;
        (object_resolver)(placed_vma, name)
    }

    fn eval(&mut self, expression: &Expression<'_>) -> Result<u64> {
        match expression {
            Expression::Number(value) => Ok(*value),
            Expression::LocationCounter => Ok(self.current_vma),
            Expression::Symbol(name) => self.resolve_script_symbol(name),
            Expression::Addr(name) => self
                .sections
                .get(&name.to_vec())
                .map(|section| section.vma_start)
                .ok_or_else(|| {
                    crate::error!(
                        "Wasm linker script `{}`: ADDR: section `{}` is not defined yet",
                        self.path.display(),
                        String::from_utf8_lossy(name)
                    )
                }),
            Expression::Add(lhs, rhs) => Ok(self.eval(lhs)?.wrapping_add(self.eval(rhs)?)),
            Expression::Subtract(lhs, rhs) => Ok(self.eval(lhs)?.wrapping_sub(self.eval(rhs)?)),
            Expression::Multiply(lhs, rhs) => Ok(self.eval(lhs)?.wrapping_mul(self.eval(rhs)?)),
            Expression::Divide(lhs, rhs) => {
                let divisor = self.eval(rhs)?;
                if divisor == 0 {
                    return Err(crate::error!(
                        "Wasm linker script `{}`: division by zero in expression",
                        self.path.display()
                    ));
                }
                Ok(((self.eval(lhs)? as i64).wrapping_div(divisor as i64)) as u64)
            }
            Expression::Modulo(lhs, rhs) => {
                let divisor = self.eval(rhs)?;
                if divisor == 0 {
                    return Err(crate::error!(
                        "Wasm linker script `{}`: modulo by zero in expression",
                        self.path.display()
                    ));
                }
                Ok(((self.eval(lhs)? as i64).wrapping_rem(divisor as i64)) as u64)
            }
            Expression::LessThan(lhs, rhs) => Ok(u64::from(self.eval(lhs)? < self.eval(rhs)?)),
            Expression::GreaterThan(lhs, rhs) => Ok(u64::from(self.eval(lhs)? > self.eval(rhs)?)),
            Expression::LessEqual(lhs, rhs) => Ok(u64::from(self.eval(lhs)? <= self.eval(rhs)?)),
            Expression::GreaterEqual(lhs, rhs) => Ok(u64::from(self.eval(lhs)? >= self.eval(rhs)?)),
            Expression::Equal(lhs, rhs) => Ok(u64::from(self.eval(lhs)? == self.eval(rhs)?)),
            Expression::NotEqual(lhs, rhs) => Ok(u64::from(self.eval(lhs)? != self.eval(rhs)?)),
            Expression::BitwiseAnd(lhs, rhs) => Ok(self.eval(lhs)? & self.eval(rhs)?),
            Expression::BitwiseOr(lhs, rhs) => Ok(self.eval(lhs)? | self.eval(rhs)?),
            Expression::BitwiseXor(lhs, rhs) => Ok(self.eval(lhs)? ^ self.eval(rhs)?),
            Expression::LeftShift(lhs, rhs) => {
                Ok(self.eval(lhs)?.wrapping_shl(self.eval(rhs)? as u32))
            }
            Expression::RightShift(lhs, rhs) => {
                Ok(self.eval(lhs)?.wrapping_shr(self.eval(rhs)? as u32))
            }
            Expression::LogicalAnd(lhs, rhs) => {
                Ok(u64::from(self.eval(lhs)? != 0 && self.eval(rhs)? != 0))
            }
            Expression::LogicalOr(lhs, rhs) => {
                Ok(u64::from(self.eval(lhs)? != 0 || self.eval(rhs)? != 0))
            }
            Expression::LogicalNot(expr) => Ok(u64::from(self.eval(expr)? == 0)),
            Expression::BitwiseNot(expr) => Ok(!self.eval(expr)?),
            Expression::Negate(expr) => Ok(self.eval(expr)?.wrapping_neg()),
            Expression::Align(alignment, expression) => {
                let alignment = self.eval(alignment)?;
                let value = match expression {
                    Some(expression) => self.eval(expression)?,
                    None => self.current_vma,
                };
                align_up(value, alignment, self.path, "ALIGN")
            }
            Expression::Ternary(condition, if_true, if_false) => {
                if self.eval(condition)? != 0 {
                    self.eval(if_true)
                } else {
                    self.eval(if_false)
                }
            }
            Expression::Sizeof(_) => Err(unsupported(self.path, "SIZEOF")),
            Expression::Alignof(_) => Err(unsupported(self.path, "ALIGNOF")),
            Expression::Origin(_) => Err(unsupported(self.path, "ORIGIN")),
            Expression::Length(_) => Err(unsupported(self.path, "LENGTH")),
            Expression::Loadaddr(_) => Err(unsupported(self.path, "LOADADDR")),
            Expression::Min(_, _) => Err(unsupported(self.path, "MIN")),
            Expression::Max(_, _) => Err(unsupported(self.path, "MAX")),
            Expression::SegmentStart(_, _) => Err(unsupported(self.path, "SEGMENT_START")),
            Expression::SizeofHeaders => Err(unsupported(self.path, "SIZEOF_HEADERS")),
            Expression::Defined(_) => Err(unsupported(self.path, "DEFINED")),
            Expression::Assert(_) => Err(unsupported(self.path, "ASSERT in an expression")),
        }
    }
}

fn align_up(value: u64, alignment: u64, path: &Path, what: &str) -> Result<u64> {
    if alignment == 0 || !alignment.is_power_of_two() {
        return Err(crate::error!(
            "Wasm linker script `{}`: {} value {} is not a power of two",
            path.display(),
            what,
            alignment
        ));
    }
    value.checked_next_multiple_of(alignment).ok_or_else(|| {
        crate::error!(
            "Wasm linker script `{}`: {} alignment overflow",
            path.display(),
            what
        )
    })
}

fn check_address(is_64: bool, value: u64, path: &Path, what: &str) -> Result<()> {
    if !is_64 && value > u64::from(u32::MAX) {
        return Err(crate::error!(
            "Wasm linker script `{}`: {} 0x{:x} does not fit in the Wasm32 address space",
            path.display(),
            what,
            value
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path() -> &'static Path {
        Path::new("test-script.ld")
    }

    fn parse(src: &str) -> LinkerScript<'_> {
        LinkerScript::parse(src.as_bytes(), path()).expect("script should parse")
    }

    fn validate_src(src: &str) -> Result<()> {
        let script = LinkerScript::parse(src.as_bytes(), path())?;
        validate(&script, path())
    }

    fn spec(
        object_index: usize,
        layout_index: usize,
        original_index: u32,
        name: &str,
        alignment: u64,
        size: u64,
    ) -> SegmentSpec {
        SegmentSpec {
            object_index,
            layout_index,
            original_index,
            name: name.to_owned(),
            file_display: "test.o".to_owned(),
            alignment,
            size,
        }
    }

    fn place<F>(
        src: &str,
        specs: Vec<SegmentSpec>,
        is_64: bool,
        resolver: F,
    ) -> Result<PlaceOutcome>
    where
        F: FnMut(&HashMap<(usize, u32), u64>, &[u8]) -> Result<u64>,
    {
        let script = LinkerScript::parse(src.as_bytes(), path())?;
        validate(&script, path())?;
        place_with_specs(&script, path(), src.as_bytes(), specs, is_64, resolver)
    }

    fn no_object_symbols(_placed: &HashMap<(usize, u32), u64>, name: &[u8]) -> Result<u64> {
        Err(undefined_symbol(path(), name))
    }

    #[test]
    fn placement_separates_vma_and_lma() {
        let src = r#"
SECTIONS {
    . = ALIGN(0x100);
    .data 0x1000 : AT(0x2000) {
        __start = .;
        *(.data.a)
        __mid = .;
        *(.data.b)
        __end = .;
        ASSERT(__end - __start == 12, "size mismatch");
    }
    .empty : {
        __empty = .;
    }
}
ASSERT(ADDR(.data) == 0x1000, "ADDR mismatch");
ASSERT(__empty == 0x100c, "empty section mismatch");
"#;
        let specs = vec![
            spec(0, 0, 0, ".data.a", 4, 4),
            spec(0, 1, 1, ".data.b", 8, 4),
        ];
        let outcome = place(src, specs, false, no_object_symbols).unwrap();

        assert_eq!(outcome.symbols_by_name[b"__start".as_slice()], 0x1000);
        assert_eq!(outcome.symbols_by_name[b"__mid".as_slice()], 0x1004);
        assert_eq!(outcome.symbols_by_name[b"__end".as_slice()], 0x100c);
        assert_eq!(outcome.symbols_by_name[b"__empty".as_slice()], 0x100c);
        assert_eq!(outcome.max_lma_end, 0x200c);

        assert_eq!(outcome.placements.len(), 2);
        let first = outcome.placements[0];
        assert_eq!(
            (first.layout_index, first.vma, first.lma),
            (0, 0x1000, 0x2000)
        );
        let second = outcome.placements[1];
        assert_eq!(
            (second.layout_index, second.vma, second.lma),
            (1, 0x1008, 0x2008)
        );
    }

    #[test]
    fn lma_defaults_to_vma_per_section() {
        let src = r"
SECTIONS {
    . = 0x100;
    .data : { *(.data) }
    .more : ALIGN(0x10) { *(.more) }
}
";
        let specs = vec![spec(0, 0, 0, ".data", 1, 4), spec(0, 1, 1, ".more", 1, 4)];
        let outcome = place(src, specs, false, no_object_symbols).unwrap();
        assert_eq!(outcome.placements[0].vma, 0x100);
        assert_eq!(outcome.placements[0].lma, 0x100);
        assert_eq!(outcome.placements[1].vma, 0x110);
        assert_eq!(outcome.placements[1].lma, 0x110);
    }

    #[test]
    fn sort_discard_and_first_match_keep() {
        let src = r"
SECTIONS {
    .sorted 0x100 : {
        *(.data.a)
        *(.data.b)
    }
    .ordered 0x200 : {
        *(SORT_BY_NAME(.data.s*))
    }
    /DISCARD/ : { *(.data.drop) }
}
";
        let specs = vec![
            spec(0, 0, 0, ".data.b", 1, 4),
            spec(0, 1, 1, ".data.a", 1, 4),
            spec(0, 2, 2, ".data.sb", 1, 4),
            spec(0, 3, 3, ".data.sa", 1, 4),
            spec(0, 4, 4, ".data.drop", 1, 4),
        ];
        let outcome = place(src, specs, false, no_object_symbols).unwrap();
        assert_eq!(outcome.placements.len(), 4);
        // .data.a sorts before .data.b because it appears first in the script.
        assert_eq!(outcome.placements[0].layout_index, 1);
        assert_eq!(outcome.placements[0].vma, 0x100);
        assert_eq!(outcome.placements[1].layout_index, 0);
        assert_eq!(outcome.placements[1].vma, 0x104);
        // SORT_BY_NAME sorts .data.sa before .data.sb.
        assert_eq!(outcome.placements[2].layout_index, 3);
        assert_eq!(outcome.placements[2].vma, 0x200);
        assert_eq!(outcome.placements[3].layout_index, 2);
        assert_eq!(outcome.placements[3].vma, 0x204);

        let script = parse(
            r"
SECTIONS {
    .keep : { KEEP(*(.data.keep)) }
    /DISCARD/ : { *(.data.drop) }
}
",
        );
        assert_eq!(
            first_match_disposition(&script, ".data.keep"),
            Some(MatchDisposition::Place { must_keep: true })
        );
        assert_eq!(
            first_match_disposition(&script, ".data.drop"),
            Some(MatchDisposition::Discard)
        );
        assert_eq!(first_match_disposition(&script, ".data.other"), None);
    }

    #[test]
    fn object_symbols_resolve_after_they_are_placed() {
        let src = r"
SECTIONS {
    .data 0x1000 : {
        *(.data.a)
        __after = obj_sym;
    }
}
";
        let resolver = |placed: &HashMap<(usize, u32), u64>, name: &[u8]| -> Result<u64> {
            if name == b"obj_sym" {
                Ok(*placed.get(&(0, 0)).expect("segment placed") + 4)
            } else {
                Err(undefined_symbol(path(), name))
            }
        };
        let outcome = place(src, vec![spec(0, 0, 0, ".data.a", 1, 16)], false, resolver).unwrap();
        assert_eq!(outcome.symbols_by_name[b"__after".as_slice()], 0x1004);
    }

    #[test]
    fn orphan_and_forward_reference_errors() {
        let src = "SECTIONS { .data : { *(.data) } }";
        let error = place(
            src,
            vec![spec(0, 0, 0, ".other", 1, 4)],
            false,
            no_object_symbols,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("is not placed by the linker script"));
        assert!(error.contains(".other"));

        let src = r"
SECTIONS {
    .data : {
        __early = __later;
        *(.data)
    }
    __later = 1;
}
";
        let error = place(
            src,
            vec![spec(0, 0, 0, ".data", 1, 4)],
            false,
            no_object_symbols,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("used before its assignment"));
    }

    #[test]
    fn assert_failure_includes_location() {
        let src = "SECTIONS { .data : { *(.data) } }\nASSERT(1 == 0, \"boom\")\n";
        let error = place(
            src,
            vec![spec(0, 0, 0, ".data", 1, 4)],
            false,
            no_object_symbols,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("test-script.ld"));
        assert!(error.contains("boom"));
    }

    #[test]
    fn wasm32_rejects_out_of_range_address() {
        let src = "SECTIONS { .data 0x100000000 : { *(.data) } }";
        let error = place(
            src,
            vec![spec(0, 0, 0, ".data", 1, 4)],
            false,
            no_object_symbols,
        )
        .err()
        .unwrap()
        .to_string();
        assert!(error.contains("does not fit in the Wasm32 address space"));
    }

    #[test]
    fn validation_rejects_unsupported_constructs() {
        let cases: &[(&str, &str)] = &[
            (
                "EXCLUDE_FILE",
                "SECTIONS { .text : { EXCLUDE_FILE(foo.o) *(.text) } }",
            ),
            ("FILL", "SECTIONS { .text : { FILL(1) } }"),
            ("BYTE", "SECTIONS { .text : { BYTE(1) } }"),
            ("SHORT", "SECTIONS { .text : { SHORT(1) } }"),
            ("LONG", "SECTIONS { .text : { LONG(1) } }"),
            ("QUAD", "SECTIONS { .text : { QUAD(1) } }"),
            ("PROVIDE", "PROVIDE(x = 1)"),
            ("PROVIDE_HIDDEN", "PROVIDE_HIDDEN(x = 1)"),
            (
                "SORT_BY_ALIGNMENT",
                "SECTIONS { .text : { *(SORT_BY_ALIGNMENT(.text.*)) } }",
            ),
            ("MEMORY", "MEMORY { ram : ORIGIN = 0, LENGTH = 0x100 }"),
            ("PHDRS", "PHDRS { text PT_LOAD; }"),
            ("ENTRY", "ENTRY(_start)"),
            ("OVERLAY", "OVERLAY { .text : { *(.text) } }"),
            (
                "OUTPUT_ARCH",
                "OUTPUT_ARCH(wasm32)\nSECTIONS { .text : { *(.text) } }",
            ),
            (
                "section attribute",
                "SECTIONS { .text (NOLOAD) : { *(.text) } }",
            ),
            (
                "region placement",
                "SECTIONS { .text : { *(.text) } > ram }",
            ),
            ("FILL", "SECTIONS { .text : { *(.text) } = 0 }"),
            ("CONSTRUCTORS", "SECTIONS { .text : { CONSTRUCTORS } }"),
            ("SIZEOF", "SECTIONS { . = SIZEOF(.text); }"),
            (
                "input file patterns",
                "SECTIONS { .text : { foo.o(.text) } }",
            ),
        ];

        for (construct, src) in cases {
            let error = validate_src(src)
                .expect_err("expected unsupported construct error")
                .to_string();
            assert!(
                error.contains(construct),
                "expected `{construct}` in error, got: {error}"
            );
            assert!(
                error.contains("not supported"),
                "expected `not supported` in error, got: {error}"
            );
        }
    }

    #[test]
    fn validation_rejects_duplicate_sections_and_symbols() {
        assert!(validate_src("SECTIONS { .data : { *(.a) } .data : { *(.b) } }").is_err());
        assert!(validate_src("SECTIONS { .data : { x = 1; x = 2; } }").is_err());
        assert!(validate_src("x = 1; x = 2;").is_err());
    }
}
