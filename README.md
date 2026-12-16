# Cookbook

The family recipes, kept on your own computer. One program for Windows
(`cookbook.exe`) or Linux (`cookbook`), with nothing else to install.

- **Recipes** in chapters (Breakfast, Mains, Baking…) and any number of
  collections (Weeknights, Christmas…). Search looks in names, descriptions,
  ingredients and sources.
- **Ingredients that scale:** each kept as amount, unit and ingredient, so
  changing the serves changes the amounts. Paste a list and it's split up.
- **Pictures:** drop photos on the window, or a photo of the original card.
- **Made it:** mark the day you cooked it, and keep notes on what you changed.
- **Shopping list:** add a recipe's ingredients; the same things add up.
- **Cook mode:** one step at a time in big type, with that step's ingredients,
  timers from the times in the step, and the screen kept on.
- **Print** a recipe or the shopping list: Cookbook makes an A4 PDF, sends it to the printer on Linux (CUPS) or opens it in the PDF viewer on Windows, or saves it.
- **Phil's Imports:** bring in recipes written in the Word recipe template
  (`.doc` or `.docx`), a folder of hundreds at once, checked before they're
  added, with each put in a chapter and an undo afterwards.

The cookbook is one `.cookbook` file in a folder you choose. It saves itself
a moment after each change, is locked while open so two computers can't
change it at once, and keeps dated backups in a `Backups` folder beside it.

Run `cookbook --sample` to look around a made-up cookbook. Add
`--import FOLDER` to start Phil's Imports on a folder or file straight away.

## Download

From the [Releases page](https://github.com/TimsterAudio/Cookbook/releases):
`cookbook-windows-x64.exe` for Windows, or `cookbook-linux-x64.tar.gz` for
Linux. Each is the whole program. GitHub Actions builds both for every push
to `main` ("Latest build") and for each version tag such as `v0.1.0`.

The [user guide](docs/user-guide.md) is on each release too, as
`Cookbook-user-guide.pdf`. After changing `docs/user-guide.md`, run
`python3 docs/build_guide.py` (needs `pip install markdown` and Playwright)
to make the PDF again.

## Building

```sh
cargo build --release                                   # Linux
cargo build --release --target x86_64-pc-windows-gnu    # Windows (needs gcc-mingw-w64-x86-64)
```

Checks: `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
`cargo test --workspace`. `cargo run -p cookbook-core --example sample_book -- Sample.cookbook`
writes the sample, with a few drawn pictures, as a file.

Fonts: Fraunces and Inter, under the SIL Open Font License (`assets/fonts/OFL.txt`).
