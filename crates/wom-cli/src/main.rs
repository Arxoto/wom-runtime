mod clipboard;

use std::{
    fs::{self, File},
    io::{self, BufRead, BufReader, Write},
    path::{Path, PathBuf},
    str::FromStr,
};

use anyhow::Result;
use serde::{Deserialize, Serialize};
use strum::IntoEnumIterator;
use thiserror::Error;
use wom_core::{
    launcher::{LauncherItem, LauncherItemType, LauncherRuntime},
    runner_helper, search,
    sys_action::{SysAction, SysActionHandler},
};

use crate::clipboard::{Clipboard, ClipboardError};

const DISPLAY_LINES_IN_PAGE: usize = 10;
const DISPLAY_ITEM_NAME_WIDTH: usize = 50;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
struct Config {
    #[serde(default)]
    launcher_manifest: String,
    field_split_tag: Option<String>,
    param_placeholder_tag: Option<String>,
    display_lines_in_page: usize,
    display_item_name_width: usize,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            launcher_manifest: Default::default(),
            field_split_tag: Default::default(),
            param_placeholder_tag: Default::default(),
            display_lines_in_page: DISPLAY_LINES_IN_PAGE,
            display_item_name_width: DISPLAY_ITEM_NAME_WIDTH,
        }
    }
}

fn config_dir() -> Result<PathBuf> {
    let home_dir = dirs::home_dir().ok_or(CliError::HomeNotFound)?;
    let config_dir = home_dir.join(".wom");
    if !config_dir.exists() {
        fs::create_dir_all(config_dir.clone())?;
    }
    Ok(config_dir)
}

fn load_config() -> Result<Config> {
    let config_file = config_dir()?.join("config.json");
    println!("use config_file: {}", config_file.to_string_lossy());
    if config_file.exists() {
        let file = File::open(config_file)?;
        let config: Config = serde_json::from_reader(file)?;
        Ok(config)
    } else {
        let file = File::create(config_file)?;
        let config = Config::default();
        serde_json::to_writer_pretty(file, &config)?;
        Ok(config)
    }
}

fn default_launcher_manifest_path() -> Result<PathBuf> {
    Ok(config_dir()?.join("launcher-manifest.txt"))
}

impl Config {
    fn get_launcher_manifest_path(&self) -> Result<PathBuf> {
        if self.launcher_manifest.is_empty() {
            default_launcher_manifest_path()
        } else {
            Ok(PathBuf::from(self.launcher_manifest.clone()))
        }
    }

    fn gen_runtime(&self) -> LauncherRuntime {
        LauncherRuntime {
            field_split_tag: self.field_split_tag.clone(),
            param_placeholder_tag: self.param_placeholder_tag.clone(),
        }
    }
}

fn load_launcher_items(
    path: impl AsRef<Path>,
    launcher_runtime: &mut LauncherRuntime,
) -> Result<Vec<LauncherItem>> {
    let mut items: Vec<LauncherItem> = Vec::new();

    let path = path.as_ref();
    println!("use launcher-manifest: {}", path.to_string_lossy());
    if !path.exists() {
        launcher_runtime.field_split_tag = None;
        let mut context = String::new();

        for ele in SysAction::iter() {
            let sys_name = ele.to_string();
            let line = launcher_runtime.gen_sys_line_simple(sys_name);
            context.push_str(&line);
            context.push('\n');
        }
        context.push('\n');
        context.push_str(runner_helper::recommend_launcher_manifest());

        File::create(path)?.write_all(context.as_bytes())?;
    }

    // let conetnt = fs::read_to_string(path)?;
    let file = File::open(path)?;

    let reader = BufReader::new(file);
    for line in reader.lines() {
        let line = line?;

        let parsed = launcher_runtime.parse_line(&line)?;

        match parsed {
            wom_core::launcher::LauncherParsed::None => {}
            wom_core::launcher::LauncherParsed::One(launcher_item) => items.push(launcher_item),
            wom_core::launcher::LauncherParsed::Vec(launcher_items) => items.extend(launcher_items),
        }
    }

    items.sort_by_key(|item| item.get_priority());
    Ok(items)
}

struct CliEngine {
    launcher_runtime: LauncherRuntime,
    sys_action_handler: SysActionHandler,

    items: Vec<LauncherItem>,
    search_k: Option<String>,
    searched_indexs: Vec<usize>,
    display_current_page: usize,
    display_lines_in_page: usize,
    display_item_name_width: usize,

    clipboard: Clipboard,
}

impl CliEngine {
    fn new(config: Config) -> Result<Self> {
        let launcher_manifest_path = config.get_launcher_manifest_path()?;
        let mut launcher_runtime = config.gen_runtime();
        let items = load_launcher_items(launcher_manifest_path, &mut launcher_runtime)?;
        Ok(CliEngine {
            launcher_runtime,
            sys_action_handler: Default::default(),
            items,
            search_k: None,
            searched_indexs: Vec::new(),
            display_current_page: 0,
            display_lines_in_page: config.display_lines_in_page,
            display_item_name_width: config.display_item_name_width,
            clipboard: Clipboard::default(),
        })
    }

    fn cleanup(&self) {
        self.clipboard.cleanup();
    }

    fn research(&mut self) {
        self.search_k = None;
    }

    fn search(&mut self, k_input: &str) {
        self.display_current_page = 0;
        if self.search_k.as_deref() == Some(k_input) {
            println!(
                "same as the last search keyword ({} items)",
                self.searched_indexs.len()
            );
            return;
        }

        let search_result = search::search_items(self.items.iter(), k_input);

        let capacity = search_result.list_eq.len()
            + search_result.list_starts_with.len()
            + search_result.list_contains.len()
            + search_result.list_match.len();
        let mut searched_indexs: Vec<usize> = Vec::with_capacity(capacity);
        for ll in &[
            search_result.list_eq,
            search_result.list_starts_with,
            search_result.list_contains,
            search_result.list_match,
        ] {
            searched_indexs.extend(ll.iter().map(|(i, _)| *i));
        }

        self.search_k = Some(k_input.to_string());
        self.searched_indexs = searched_indexs;
        println!("found {} items!", self.searched_indexs.len());
    }

    fn next_page(&mut self) {
        self.display_current_page += 1;
        println!("current page: {}", self.display_current_page);
    }

    fn prev_page(&mut self) {
        // 下限保持为0
        self.display_current_page = self.display_current_page.saturating_sub(1);
        println!("current page: {}", self.display_current_page);
    }

    fn goto_page(&mut self, page: usize) {
        self.display_current_page = page;
        println!("current page: {}", self.display_current_page);
    }

    fn print_page(&self) {
        let formatted_width = self.display_item_name_width;
        let page = self.display_current_page;
        let total = self.searched_indexs.len();
        let l_offset = page * self.display_lines_in_page;
        let r_offset = l_offset + self.display_lines_in_page;
        let l_offset = l_offset.min(total);
        let r_offset = r_offset.min(total);

        println!("\n>>>>>>>>> page {page}: [{l_offset}, {r_offset}) / total {total} <<<<<<<<<\n");

        let Some(item_index_list) = self.searched_indexs.get(l_offset..r_offset) else {
            println!("\n--------- empty page ---------\n");
            return;
        };

        println!(
            "{:<6}  {:<6}  {:<formatted_width$}    desc",
            "id", "type", "name"
        );
        for (id, index) in item_index_list.iter().enumerate() {
            let index = *index;
            let Some(item) = self.items.get(index) else {
                break;
            };
            let desc = match item {
                LauncherItem::Sys { .. } => "",
                LauncherItem::Web { url, .. } => url,
                LauncherItem::Scan { path, .. } => &path.to_string_lossy(),
                LauncherItem::Snip { snippets, .. } => &snippets.replace("\n", "\n             | "),
            };
            println!(
                "{:<6}  {:<6}  {:<formatted_width$}    {}",
                id,
                item.get_type(),
                item.get_name(),
                desc
            );
        }

        println!("\n>>>>>>>>>      End of this page      <<<<<<<<<\n");
    }

    fn print_example(&self) {
        println!("\nlauncher_manifest examples:");
        for item_type in LauncherItemType::iter() {
            let line = item_type.example();
            let tag = self.launcher_runtime.get_field_split_tag();
            let line = line.join(tag);
            println!("{}", line);
        }
        println!();
        let list_types = runner_helper::help_list_types();
        println!(
            "launcher_item_types: {}",
            list_types.launcher_item_types.join(", ")
        );
        println!("base_dir_types: {}", list_types.base_dir_types.join(", "));
        println!("file_types: {}", list_types.file_types.join(", "));
        println!(
            "sys_action_types: {}",
            list_types.sys_action_types.join(", ")
        );
    }

    fn print_help() {
        let help = r#"
input `/<keyword>` to search, and will drop chars which after whitespace;
input `<command> [param]` to execute command;
    `{s|search} [keyword]` to force search, if "keyword" not exists, will show all items
    `{p|page}` to print current page
    `n` next page
    `N` prev page
    `{g|goto} <page_number>` goto page
    `{.|r|run} [id [param]]` to run with param if exists, default id is 0
    `<id> [param]`         to run with param if exists

    `ahk` print ahk script which "Global-hotkey to focus this cli window"
    `launcher-help` to display "launcher-help"
    `{?|h|help}` to display "cli-help"
    `{q|quit}` to quit
"#;
        println!("{}", help);
    }

    fn run_input(&mut self, line: &str) -> bool {
        let line: Vec<&str> = line.split_whitespace().collect();
        if line.is_empty() {
            return false;
        }

        let command = line[0];
        if let Some(k_input) = command.strip_prefix("/") {
            self.search(k_input);
            self.print_page();
            false
        } else {
            let params = &line[1..];
            self.run_cmd(command, params)
        }
    }

    fn run_cmd(&mut self, command: &str, params: &[&str]) -> bool {
        match command {
            "ahk" => {
                println!(
                    "\n===========================\n\n{}\n\n===========================\n",
                    include_str!("../global_hotkey.ahk")
                )
            }
            "launcher-help" => self.print_example(),
            "?" | "h" | "help" => CliEngine::print_help(),
            "q" | "quit" => {
                return true;
            }
            "s" | "search" => {
                self.research();
                let k_input = params.first().copied().unwrap_or("");
                self.search(k_input);
                self.print_page();
            }
            "p" | "page" => {
                self.print_page();
            }
            "n" => {
                self.next_page();
                self.print_page();
            }
            "N" => {
                self.prev_page();
                self.print_page();
            }
            "g" | "goto" => {
                if let Some(goto_page) = params.first() {
                    if let Ok(goto_page) = goto_page.parse::<usize>() {
                        self.goto_page(goto_page);
                        self.print_page();
                    } else {
                        println!("`goto` command need a <usize> param to go");
                    }
                } else {
                    println!("`goto` command need a <usize> param to go");
                }
            }
            "." | "r" | "run" => {
                let id = params.first().copied().unwrap_or("0");
                let params = params.get(1..).unwrap_or(&[]);
                self.do_run(id, params);
            }
            _ if command.chars().all(|c| c.is_ascii_digit()) => {
                self.do_run(command, params);
            }
            _ => {
                println!("unknown command!");
                CliEngine::print_help();
            }
        }
        false
    }

    fn do_run(&mut self, id: &str, params: &[&str]) {
        let id = id.parse::<usize>();
        if let Ok(id) = id {
            let page = self.display_current_page;
            let offset = page * self.display_lines_in_page;
            let real_id = offset + id;
            let index = self.searched_indexs.get(real_id);

            if let Some(index) = index {
                let index = *index;
                if let Some(item) = self.items.get(index) {
                    let name = item.get_name();
                    println!("run item: < {name} > ...");
                    let result: Result<(), CliError> = match item {
                        LauncherItem::Sys { name, .. } => {
                            if let Ok(sys_action) = SysAction::from_str(name) {
                                self.sys_action_handler
                                    .execute(sys_action)
                                    .map_err(|e| e.into())
                            } else {
                                Err(CliError::UnknownSystemAction(name.to_string()))
                            }
                        }
                        LauncherItem::Web { url, .. } => {
                            println!("open web url ...");
                            let params: Vec<String> = params
                                .iter()
                                .copied()
                                .map(runner_helper::encode_percent)
                                .collect();
                            let params = &params;
                            let s = url.clone();
                            let s = &self.launcher_runtime.replace_params(s, params);
                            open::that(s).map_err(|e| CliError::FailedOpen(url.clone(), e))
                        }
                        LauncherItem::Scan { path, .. } => {
                            println!("open path ...");
                            open::that(path).map_err(|e| {
                                CliError::FailedOpen(path.to_string_lossy().into_owned(), e)
                            })
                        }
                        LauncherItem::Snip { snippets, .. } => {
                            println!("clipboard write_text ...");
                            let s = snippets.clone();
                            let s = &self.launcher_runtime.replace_params(s, params);
                            self.clipboard.write_text(s).map_err(|e| e.into())
                        }
                    };
                    match result {
                        Ok(_) => println!("executed successfully!"),
                        Err(e) => println!("failed to execute: {e}"),
                    }
                } else {
                    let len = self.items.len();
                    println!("error: item not found, index {index}, len(items) = {len}");
                }
            } else {
                let len = self.searched_indexs.len();
                println!(
                    "error: index not found, id {id} (page {page}, offset {offset}, offset+id = {real_id}, len(searched_indexs) = {len})"
                );
            }
        } else {
            println!("`run` command need a <usize> id to run, or empty id to run first");
        }
    }
}

#[derive(Debug, Error)]
enum CliError {
    #[error("home dir not found")]
    HomeNotFound,
    #[error("unknown system action: {0}")]
    UnknownSystemAction(String),
    #[error(transparent)]
    WomLibError(#[from] wom_core::Error),
    #[error("failed open: {0}")]
    FailedOpen(String, #[source] std::io::Error),
    #[error("failed clipboard")]
    FailedClipboard(#[from] ClipboardError),
}

fn main() -> Result<()> {
    let config = load_config()?;
    let mut cli_engine = CliEngine::new(config)?;

    println!("hello!");

    ctrlc::set_handler(|| {
        println!("\nforce quit!");
        std::process::exit(130);
    })?;

    let mut reader = io::stdin().lock();
    let mut input = String::new();

    // repl-cli
    CliEngine::print_help();
    loop {
        print!("\n\n\ninput > ");
        io::stdout().flush()?;

        input.clear();
        match reader.read_line(&mut input)? {
            0 => {
                // EOF：Unix 下 Ctrl+D
                break;
            }
            _ => {
                let command = input.trim();
                if command.is_empty() {
                    continue;
                }
                let will_quit = cli_engine.run_input(command);
                if will_quit {
                    break;
                }
            }
        }
    }

    println!("\nbye!");
    cli_engine.cleanup();
    Ok(())
}
