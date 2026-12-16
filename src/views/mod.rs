//! The screens: the list of recipes, one recipe, the recipe editor, the
//! shopping list, Phil's Imports, settings, and the start screen when
//! nothing is open.

pub mod browse;
pub mod cook;
pub mod edit;
pub mod imports;
pub mod recipe;
pub mod settings;
pub mod shopping;
pub mod start;

use cookbook_core::model::{Chapter, Collection, Id, Summary};
use cookbook_core::Book;

pub fn today() -> jiff::civil::Date {
    jiff::Zoned::now().date()
}

/// What the screens need to know about the whole cookbook, read again
/// after every change.
#[derive(Default)]
pub struct Lookup {
    pub generation: u64,
    pub title: String,
    pub chapters: Vec<Chapter>,
    pub collections: Vec<Collection>,
    pub recipes: Vec<Summary>,
    /// Shopping list items not yet ticked.
    pub shopping_left: usize,
}

impl Lookup {
    pub fn read(book: &Book, generation: u64) -> Lookup {
        Lookup {
            generation,
            title: book.title(),
            chapters: book.chapters().unwrap_or_default(),
            collections: book.collections().unwrap_or_default(),
            recipes: book.summaries().unwrap_or_default(),
            shopping_left: book
                .shopping()
                .map(|l| l.iter().filter(|i| !i.ticked).count())
                .unwrap_or(0),
        }
    }

    pub fn chapter(&self, id: Option<Id>) -> Option<&str> {
        let id = id?;
        self.chapters
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.as_str())
    }

    pub fn collection(&self, id: Id) -> Option<&str> {
        self.collections
            .iter()
            .find(|c| c.id == id)
            .map(|c| c.name.as_str())
    }
}
