use std::{error::Error, fmt::Debug, path::PathBuf};

use serde::Serialize;
use thiserror::Error;

pub trait PluginDescTrait: Debug + Clone + Serialize + From<String> + From<PathBuf> {}

#[derive(Debug, Clone, Serialize)]
pub struct PluginItem<'a, D: PluginDescTrait> {
    pub plugin_id: &'a str,
    pub inner_type: String,
    pub priority: i16,
    pub keywords: Vec<String>,
    pub name: String,
    pub desc: D,
}

pub trait Plugin<'a, D: PluginDescTrait + 'a> {
    fn get_plugin_id(&self) -> &str;
    fn get_items(&self) -> &[PluginItem<'a, D>];
    fn get_actions(&self, inner_index: usize) -> &[&str];
    fn execute(
        &mut self,
        inner_index: usize,
        action: Option<&str>,
        params: &[impl AsRef<str>],
    ) -> Result<(), PluginError>;
}

#[derive(Debug, Error)]
pub enum PluginError {
    #[error("item not found")]
    ItemNotFound,
    #[error("inner type invalid ({inner_type} in {plugin_id})")]
    InnerTypeInvalid {
        plugin_id: String,
        inner_type: String,
    },
    #[error("{0}")]
    Msg(String),
    #[error(transparent)]
    Err(#[from] Box<dyn Error>),
}
