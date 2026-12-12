//! A made-up cookbook to look around in (`cookbook --sample`). Every recipe,
//! note and name here is invented.

use jiff::civil::Date;
use jiff::ToSpan;

use crate::book::Book;
use crate::model::Recipe;

struct S {
    name: &'static str,
    chapter: &'static str,
    description: &'static str,
    prep: u32,
    cook: u32,
    serves: u32,
    rating: u8,
    source: &'static str,
    favourite: bool,
    collections: &'static [&'static str],
    ingredients: &'static str,
    method: &'static str,
    /// Days ago it was made.
    cooked: &'static [i64],
    notes: &'static [(i64, &'static str)],
}

const RECIPES: &[S] = &[
    S {
        name: "Lemon chicken traybake",
        chapter: "Mains",
        description: "Everything in one tray: crisp chicken, soft garlic and potatoes that soak up the lemon.",
        prep: 10,
        cook: 30,
        serves: 4,
        rating: 5,
        source: "Nan's card box",
        favourite: true,
        collections: &["Weeknights"],
        ingredients: "8 chicken thighs, skin on\n600 g baby potatoes, halved\n2 lemons\n1 head garlic, cloves separated\n3 tbsp olive oil\n4 sprigs thyme\n150 g green beans\nSalt and pepper",
        method: "Heat the oven to 220°C fan-forced.\nToss the potatoes, garlic and half the oil in a large tray. Roast for 10 minutes.\nRub the chicken with the rest of the oil, the zest of one lemon, salt and pepper.\nAdd the chicken skin up, with the thyme and the second lemon cut in wedges. Roast for 20 minutes.\nAdd the beans for the last 8 minutes. Squeeze the roasted lemon over to serve.",
        cooked: &[40, 26, 12, 5],
        notes: &[(5, "Drumsticks work too; add 10 minutes."), (26, "Doubled it for the barbecue, two trays.")],
    },
    S {
        name: "Pumpkin soup",
        chapter: "Soups",
        description: "Thick, golden and better the next day.",
        prep: 15,
        cook: 35,
        serves: 6,
        rating: 4,
        source: "",
        favourite: false,
        collections: &["Weeknights"],
        ingredients: "1.5 kg butternut pumpkin, peeled and chopped\n1 onion, chopped\n2 cloves garlic\n1 L chicken or vegetable stock\n125 ml cream\n1 tbsp butter\nNutmeg",
        method: "Melt the butter in a large pot and soften the onion and garlic.\nAdd the pumpkin and stock. Simmer for 25 minutes, until soft.\nBlend until smooth, stir in the cream and a grating of nutmeg.",
        cooked: &[60, 18],
        notes: &[],
    },
    S {
        name: "Beef and red wine casserole",
        chapter: "Mains",
        description: "Slow and rich, for a cold Sunday.",
        prep: 25,
        cook: 180,
        serves: 6,
        rating: 5,
        source: "",
        favourite: true,
        collections: &["Sunday roasts"],
        ingredients: "1.2 kg chuck steak, cubed\n2 tbsp plain flour\n2 tbsp olive oil\n2 onions, sliced\n3 carrots, chopped\n2 cloves garlic\n375 ml red wine\n500 ml beef stock\n2 tbsp tomato paste\n2 bay leaves",
        method: "Toss the beef in the flour and brown it in batches in the oil.\nSoften the onions, carrots and garlic in the same pot.\nAdd the wine and let it bubble for 2 minutes.\nReturn the beef with the stock, tomato paste and bay leaves.\nCover and cook at 160°C for 2½–3 hours, until tender.",
        cooked: &[90, 45],
        notes: &[(45, "Even better with mushrooms added in the last hour.")],
    },
    S {
        name: "Banana bread",
        chapter: "Baking",
        description: "For the brown bananas in the fruit bowl.",
        prep: 15,
        cook: 55,
        serves: 10,
        rating: 4,
        source: "School fete cookbook",
        favourite: false,
        collections: &["Lunchboxes"],
        ingredients: "3 ripe bananas, mashed\n125 g butter, melted\n¾ cup brown sugar\n2 eggs\n2 cups self-raising flour\n1 tsp cinnamon",
        method: "Heat the oven to 170°C and line a loaf tin.\nMix the bananas, butter, sugar and eggs.\nFold in the flour and cinnamon.\nBake for 50–55 minutes, until a skewer comes out clean.",
        cooked: &[30, 9],
        notes: &[],
    },
    S {
        name: "Anzac biscuits",
        chapter: "Baking",
        description: "Chewy in the middle, crisp at the edges.",
        prep: 10,
        cook: 15,
        serves: 24,
        rating: 5,
        source: "",
        favourite: true,
        collections: &["Lunchboxes"],
        ingredients: "1 cup rolled oats\n1 cup plain flour\n1 cup brown sugar\n¾ cup desiccated coconut\n125 g butter\n2 tbsp golden syrup\n½ tsp bicarbonate of soda\n2 tbsp boiling water",
        method: "Heat the oven to 160°C.\nMix the oats, flour, sugar and coconut.\nMelt the butter and golden syrup together.\nDissolve the bicarb in the boiling water and stir it into the butter.\nPour into the dry mix and stir well.\nRoll into balls, flatten on trays and bake for 12–15 minutes.",
        cooked: &[70, 20],
        notes: &[(20, "Take them out while they still look soft.")],
    },
    S {
        name: "Pavlova",
        chapter: "Desserts",
        description: "Crisp outside, marshmallow inside.",
        prep: 20,
        cook: 90,
        serves: 8,
        rating: 5,
        source: "Nan's card box",
        favourite: true,
        collections: &["Christmas"],
        ingredients: "4 egg whites\n1 cup caster sugar\n2 tsp cornflour\n1 tsp white vinegar\n300 ml cream, whipped\nFresh fruit to top",
        method: "Heat the oven to 150°C.\nBeat the egg whites to soft peaks, then add the sugar a spoonful at a time until glossy.\nFold in the cornflour and vinegar.\nShape into a round on a lined tray.\nBake for 1½ hours, then leave to cool in the oven with the door ajar.\nTop with cream and fruit just before serving.",
        cooked: &[350],
        notes: &[],
    },
    S {
        name: "Thai green curry",
        chapter: "Mains",
        description: "",
        prep: 10,
        cook: 20,
        serves: 4,
        rating: 4,
        source: "",
        favourite: false,
        collections: &["Weeknights"],
        ingredients: "500 g chicken breast, sliced\n2 tbsp green curry paste\n400 ml coconut milk\n150 g green beans\n1 tbsp fish sauce\n1 tsp brown sugar\nThai basil to serve",
        method: "Fry the curry paste for a minute in a little oil.\nAdd the chicken and stir until coated.\nPour in the coconut milk and simmer for 10 minutes.\nAdd the beans, fish sauce and sugar; cook 5 minutes more.\nServe with rice and basil.",
        cooked: &[14],
        notes: &[],
    },
    S {
        name: "Greek salad",
        chapter: "Sides and salads",
        description: "",
        prep: 15,
        cook: 0,
        serves: 4,
        rating: 3,
        source: "",
        favourite: false,
        collections: &[],
        ingredients: "4 tomatoes, cut in wedges\n1 cucumber, chunked\n½ red onion, sliced\n200 g feta\n½ cup kalamata olives\n3 tbsp olive oil\n1 tsp dried oregano",
        method: "Put the vegetables and olives in a bowl.\nTop with the feta, oil and oregano.",
        cooked: &[],
        notes: &[],
    },
    S {
        name: "Slow-cooked lamb shanks",
        chapter: "Mains",
        description: "Falls off the bone.",
        prep: 20,
        cook: 240,
        serves: 4,
        rating: 4,
        source: "",
        favourite: false,
        collections: &["Sunday roasts"],
        ingredients: "4 lamb shanks\n1 onion, diced\n2 carrots, diced\n400 g can chopped tomatoes\n250 ml red wine\n2 sprigs rosemary",
        method: "Brown the shanks all over.\nPut everything in the slow cooker.\nCook on low for 8 hours, or at 160°C in the oven for 4.",
        cooked: &[120],
        notes: &[],
    },
    S {
        name: "Porridge with stewed apple",
        chapter: "Breakfast",
        description: "",
        prep: 5,
        cook: 10,
        serves: 2,
        rating: 3,
        source: "",
        favourite: false,
        collections: &[],
        ingredients: "1 cup rolled oats\n2 cups milk\n1 apple, diced\n1 tbsp brown sugar\nPinch cinnamon",
        method: "Simmer the oats in the milk, stirring, for 5 minutes.\nCook the apple with the sugar, cinnamon and a splash of water until soft.\nSpoon the apple over the porridge.",
        cooked: &[3],
        notes: &[],
    },
    S {
        name: "Christmas trifle",
        chapter: "Desserts",
        description: "Made the night before.",
        prep: 40,
        cook: 0,
        serves: 12,
        rating: 4,
        source: "",
        favourite: false,
        collections: &["Christmas"],
        ingredients: "1 jam rollette, sliced\n85 g packet raspberry jelly\n600 ml custard\n300 ml cream, whipped\n2 cups mixed berries\n¼ cup sherry",
        method: "Make the jelly and let it cool but not set.\nLine a bowl with the rollette and sprinkle with sherry.\nPour over the jelly and chill until set.\nLayer the custard, berries and cream on top.",
        cooked: &[351],
        notes: &[],
    },
    S {
        name: "Tomato relish",
        chapter: "Preserves and sauces",
        description: "",
        prep: 20,
        cook: 90,
        serves: 6,
        rating: 0,
        source: "",
        favourite: false,
        collections: &["Christmas"],
        ingredients: "1 kg ripe tomatoes, chopped\n2 onions, chopped\n1 cup brown sugar\n1 cup malt vinegar\n1 tbsp curry powder\n1 tbsp mustard powder",
        method: "Put everything in a heavy pot.\nSimmer for 1½ hours, stirring often, until thick.\nSpoon into hot sterilised jars and seal.",
        cooked: &[],
        notes: &[],
    },
];

/// The sample cookbook, with days counted back from `today`.
pub fn book(today: Date) -> Book {
    let book = Book::new();
    book.set_title("The Sample Cookbook")
        .expect("the sample can be made");
    let chapters = book.chapters().expect("the sample can be made");
    let mut collections: Vec<(&str, i64)> = Vec::new();
    for s in RECIPES {
        let ago = |d: i64| today.checked_sub(d.days()).unwrap_or(today);
        let mut r = Recipe::new(today);
        r.name = s.name.into();
        r.chapter = chapters.iter().find(|c| c.name == s.chapter).map(|c| c.id);
        r.description = s.description.into();
        r.prep_min = Some(s.prep);
        r.cook_min = (s.cook > 0).then_some(s.cook);
        r.serves = Some(s.serves);
        r.rating = s.rating;
        r.source = s.source.into();
        r.favourite = s.favourite;
        r.ingredients = crate::qty::rows(s.ingredients);
        r.method = crate::model::steps(s.method);
        let added = ago(400);
        let id = book.save_recipe(&r, added).expect("the sample can be made");
        for c in s.collections {
            let cid = match collections.iter().find(|(n, _)| n == c) {
                Some((_, id)) => *id,
                None => {
                    let id = book.add_collection(c).expect("the sample can be made");
                    collections.push((c, id));
                    id
                }
            };
            book.set_in_collection(id, cid, true)
                .expect("the sample can be made");
        }
        for d in s.cooked {
            book.mark_cooked(id, ago(*d))
                .expect("the sample can be made");
        }
        for (d, text) in s.notes {
            book.add_note(id, ago(*d), text)
                .expect("the sample can be made");
        }
    }
    book.add_shopping("Milk").expect("the sample can be made");
    book.add_shopping("Bread").expect("the sample can be made");
    book
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_sample_has_recipes() {
        let book = super::book(jiff::civil::date(2026, 12, 11));
        let all = book.summaries().unwrap();
        assert_eq!(all.len(), super::RECIPES.len());
        assert!(all.iter().all(|s| s.chapter.is_some()));
        assert_eq!(book.collections().unwrap().len(), 4);
    }
}
