//! Everything in Cookbook that doesn't need a window: the cookbook file,
//! recipes and their pictures, quantities and scaling, the shopping list,
//! and the printable pages.

pub mod book;
pub mod error;
pub mod model;
pub mod picture;
pub mod print;
pub mod qty;
pub mod sample;
mod schema;

pub use book::Book;
pub use error::{Error, Result};
