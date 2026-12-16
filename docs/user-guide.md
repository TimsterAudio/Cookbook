# Cookbook user guide

For Cookbook 0.3.2.

Cookbook keeps the family's recipes in one file on your computer, with pictures, notes, a shopping list and printing. There is nothing to install and no account to make.

## Getting started

Cookbook is a single program file: `cookbook.exe` on Windows, `cookbook` on Linux. Put it somewhere handy and double-click it.

- **Windows:** the first time, Windows may say “Windows protected your PC” because the program isn't signed. Click **More info**, then **Run anyway**. To start it easily later, right-click the file and choose **Pin to Start** or **Send to › Desktop (create shortcut)**.
- **Linux:** make the file runnable once, with `chmod +x cookbook` in a terminal or the file's Properties › Permissions. Then double-click it, or run `./cookbook`.

The first time Cookbook starts, it offers three choices:

1. **Make a new cookbook:** choose a folder and a name. You get an empty cookbook called “The Family Cookbook” with eight chapters ready: Breakfast, Soups, Mains, Sides and salads, Baking, Desserts, Drinks, and Preserves and sauces.
2. **Open a cookbook:** pick a `.cookbook` file someone has made already.
3. **Look at a sample:** a made-up cookbook of twelve recipes to try things out. Nothing you change in the sample is kept.

After that, Cookbook opens the last cookbook you used each time it starts. Cookbooks you've opened lately are listed on the start screen too.

## Finding recipes

The list on the left is how you get around; the recipes it picks show on the right.

![The recipe list: chapters and collections on the left, recipes with pictures, times and stars on the right](images/recipes-list.png)

- **All recipes:** every recipe in the cookbook. The number beside each entry says how many recipes it holds.
- **Favourites:** recipes you've starred.
- **Chapters:** each recipe sits in one chapter, such as Mains or Baking.
- **Collections:** your own groups, such as Weeknights or Christmas. A recipe can be in as many as you like.
- **Shopping list** and **Settings** sit at the bottom, with a note saying when the cookbook was last saved.

**Search:** type in the box at the top left. It finds recipes whose name, description, ingredients or source contain every word you type, so “chicken lemon” finds the traybake but not every chicken dish. Click **Clear** beside “Searching for…” to go back to everything.

**Narrowing and sorting:** above the list, choose **Any time**, **30 min or less** or **1 hour or less** to see only quick recipes, using prep and cook times added together. **Sort** puts the list in order by:

| Sort | Puts first |
| --- | --- |
| Name | A to Z |
| Newest first | Recipes added most recently |
| Made lately | Recipes cooked most recently |
| Made most | Recipes cooked the most times |
| Best rated | Most stars |
| Quickest | Shortest total time |

Each recipe in the list shows its picture, chapter and time, how often it's been made and when, its stars, and whether it's a favourite. Click it to open it.

## Reading a recipe

A recipe opens like a two-page spread: the picture, the cooking history and the family's notes on the left; the recipe itself on the right. **‹ Recipes** at the top left goes back to the list.

![A recipe page: picture, Made count and notes on the left; ingredients and method on the right](images/recipe-page.png)

**Pictures:** the first picture shows large. If there are more, click a small one underneath to show it instead.

**Rating:** click a star to give the recipe that many stars. Click the same star again to take the rating off.

**Cooking for more or fewer people:** under Ingredients, use **−** and **+** beside “Serves 4”. The amounts change to match, rounded to sensible kitchen numbers: 1½ cups, not 1.47. A line reading “Changed from 4” appears; click **Back to as written** to return to the recipe's own amounts. Lines without a number, such as “Salt and pepper”, stay as they are.

**I made this today:** click it after cooking the recipe. The Made and Last made boxes keep count, and the list can be sorted by them. Clicked by mistake? Click **Undo** beside “Made today”.

**At the top of the recipe** are its chapter, collections and number (No. 12, if it has one), then the prep and cook times and the calories and kilojoules a serve. Under the method is the microwave line, if the recipe has one, and below everything the **Cook's notes**: tips, swaps and where the recipe came from.

**Our notes:** type a note in the box (what you changed, who loved it, what to try next time) and press Enter. Each note keeps its date, newest first. Shift+Enter starts a new line within a note. **Remove** under a note deletes it.

Along the top are:

- **Favourite:** adds the recipe to Favourites, or takes it out.
- **Collections:** tick the collections the recipe belongs in, or make a new one.
- **Cook mode:** the recipe one step at a time, in big type, for the kitchen (see Cook mode, below).
- **Print:** prints the recipe, or saves it as a PDF (see Printing a recipe, below).
- **Edit:** change anything about the recipe.

**Add to shopping list**, under the ingredients, puts them on the shopping list at the amounts showing, so scale the recipe first if you're cooking for a crowd.

## Adding and changing recipes

Click **+ New recipe** at the top of the list, or **Edit** on a recipe. Nothing changes until you click **Save**; **Cancel** leaves the recipe as it was. Only the name is needed; fill in the rest when you have it.

The editor has three parts side by side: **Pictures**, **Details**, and **Ingredients** with **Method**. On a smaller window they stack into two columns or one.

![The recipe editor: pictures, details, and ingredient rows with amount, unit and ingredient boxes, then the numbered method steps](images/recipe-editor.png)

**Details:**

| Field | What to put |
| --- | --- |
| Name | The recipe's name, such as Lemon chicken traybake |
| Chapter | The one chapter it belongs in, or No chapter |
| Prep, Cook (min) | Whole numbers, such as 20; Cookbook shows 135 as 2 hr 15 min |
| Serves | How many people the amounts are for; needed for scaling |
| Index no. | The recipe's number in your own numbering, such as 12; search for “12” to find it |
| Cal a serve, kJ a serve | Calories and kilojoules a serve, as whole numbers |
| Where it's from | Nan's card box, a magazine, a website |
| Description | A line or two about it |
| Rating | Click a star; click it again to clear |
| Collections | Click a collection to put the recipe in it, and again to take it out. To make a new one, type its name in the box and press Enter; it's made when you save |
| Favourite | Tick to add it to Favourites |

**Ingredients:** each ingredient is a row with three boxes: **Amount**, **Unit** and **Ingredient**, such as `600` · `g` · `baby potatoes, halved`. Keeping them apart is what lets Cookbook scale the recipe and add up the shopping list.

- **Amount:** a number such as 2, 1½, 1 1/2, 3/4 or a range such as 2-3. Leave it empty for things like “Salt and pepper”. Words such as “a few” are kept but don't scale.
- **Unit:** g, kg, ml, L, cup, tbsp, tsp, clove, can and so on, or leave it empty for “2 lemons”.
- **Typing quickly:** Enter moves from Amount to Unit to Ingredient, and from Ingredient starts the next row.
- **Pasting:** paste a whole list from a website or an email into any box, and Cookbook splits it into rows for you, amounts, units and all. A line ending in a colon, such as “For the sauce:”, becomes a heading.
- **Headings:** **+ Heading** adds a line such as “For the sauce” to group the ingredients under it.
- **Moving and removing:** drag the dots at the left of a row to move it up or down; **×** takes it out.

**Method:** each step has its own numbered box. Press Enter at the end of a step to start the next one, or click **+ Step**. Pasting a list of steps splits it into boxes, and any numbers you pasted in are taken off. Drag the dots to reorder steps; **×** removes one.

**Microwave and Cook's notes:** under the method. Microwave is a line about cooking it in the microwave, such as the oven's wattage and how to adjust the times. Cook's notes is for tips, swaps, what to serve it with and where the recipe came from; each line shows as its own paragraph.

**Pictures:** click the **+** tile and choose one or more JPEG, PNG or WebP files, or drag picture files from a folder onto the window. The large picture is the main one, shown in the list and printed. Click a small picture to make it the main one; hover over it and click **×** to take it off. A photo of the original handwritten card is worth keeping alongside a photo of the dish. Large photos are shrunk to a sensible size, so the cookbook file stays small. You can also drop a picture onto a recipe that's open, without clicking Edit, to add it straight away.

**Deleting a recipe:** in Edit, click **Delete recipe**, then confirm. This removes its pictures and notes too, and can't be undone, though the dated backups still hold it (see Your cookbook file, below).

## Collections and chapters

A recipe sits in one chapter, the way it would in a printed cookbook, and in as many collections as you like. Removing either never deletes a recipe.

**Collections:**

- **Make one:** click **+ New collection** in the list on the left, type a name such as Christmas and press Enter. You can also type a name in the **New collection** box in Settings, or in the Collections box while editing a recipe.
- **Put recipes in it:** open a recipe, click **Collections** at the top and tick it, or click the collection while editing the recipe.
- **Rename or delete it:** right-click it in the list on the left and choose **Rename** or **Delete collection**, or use the Collections section of Settings. Its recipes stay in the cookbook.

**Chapters** work the same way, in the list on the left or in Settings:

- **Add:** click **+ New chapter** in the list on the left, type a name and press Enter. Or type it in the **New chapter** box in Settings and click **Add**.
- **Rename:** right-click the chapter on the left and choose **Rename**, or click its name in Settings and type the new one.
- **Reorder:** in Settings, ↑ and ↓ move a chapter up or down the list.
- **Remove:** right-click it on the left and choose **Remove chapter**, or click **×** in Settings, then **Remove**. Its recipes move to No chapter and stay in the cookbook.

## Shopping list

The shopping list is kept in the cookbook, so it's the same on every computer that opens it. Click **Shopping list** at the bottom left; the number beside it is how many things are still to get.

- **From a recipe:** open the recipe, set the serves if you need to, and click **Add to shopping list**. When two recipes need the same thing, the amounts are added together: 600 g potatoes and another 600 g become 1200 g potatoes, with both recipe names underneath.
- **By hand:** type in the box at the top, such as “milk”, and press Enter or click **Add**.
- **In the shop:** tick things off as you go; they're struck through. Click **×** to take one off the list.
- **Afterwards:** **Clear ticked** removes what you've bought. **Clear all** empties the list, after asking first.
- **Print** gives a page of what's left to get, leaving ticked things off.

## Phil's Imports

Phil's Imports brings in recipes written in the Word recipe template, many at once: a few files, or a whole folder with the folders inside it. Both kinds of Word file work, .doc (Word 97 to 2003) and .docx, and nothing else needs installing. The Word files are only read, never changed.

1. Click **Phil's Imports** at the bottom left.
2. Click **Choose a folder…** to bring in every Word file in a folder and the folders inside it, or **Choose files…** to pick some.
3. Cookbook reads them and lists what it found. Nothing is added yet.
4. Look over the list, change anything you need to, and click **Import**.

**What comes in from each file:**

| In the template | In Cookbook |
| --- | --- |
| [12] and the name, in the page header | Index no. 12, and the name with its capitals tidied: LEMON SLICE becomes Lemon Slice |
| Serves 6-8 | Serves 6 (the first number, which the calories are for) |
| 410 Cal / 1716 Kj Per Serve | Cal and kJ a serve |
| Prep [15] Cook [35] | Prep 15 min, Cook 35 min. The time to serve goes in the Cook's notes |
| Microwave (1100 Watt) and its line | The Microwave line |
| Each group of ingredients, such as DAIRY | A heading, Dairy, with its ingredients under it in Amount, Unit and Ingredient boxes |
| The ticked lines under the table | The method, a step each. A step that runs onto a new line is joined back up |
| Cooks Note, Suggested Service, Integrated Recipe | Cook's notes |
| Inception and a date, in the footer | The day the recipe was added |

A recipe written out again on the next page for a different number of people is left out, since Cookbook can scale the first one. The list marks it with **Check** so you know.

**Chapters:** each recipe is put in one of the chapters you already have, so an import never makes new chapters. The folder a recipe is in decides it when its name points to a chapter: Baking, or Cakes for Baking. Otherwise the recipe's name does, read from its main word: Orange Cake with Almond Crumb goes in Baking, Chicken with Mushroom Sauce in Mains, Pumpkin Soup in Soups. A recipe with nothing to go on gets No chapter. Change any of them in the list before importing, or use **Chapter for every ticked recipe** to set them all at once.

**The list:**

- Only ticked recipes are imported. **Tick all** and **Untick all** are above the list.
- **All**, **Ticked**, **Worth a look** and **Couldn't read** show just those files.
- **Same as** means the recipe looks to be in the cookbook already, with the same number or name, or is in the import twice. It isn't ticked; tick it to import it anyway.
- **Check** means something is worth a look. Hover over the name to see what, along with the file it came from.
- Files that couldn't be read say why, such as a damaged file, a file with a password, or the blank template.

**Undo:** after importing, **Undo the import** takes out the recipes just imported, along with anything added to them since. **Import more** starts again.

## Cook mode

Click **Cook mode** at the top of a recipe when you start cooking. It fills the window with one step at a time, in type big enough to read from across the bench. Set the serves first if you're making more or less; cook mode uses those amounts.

- **For this step**, down the left, lists the ingredients the step mentions, with their amounts: “Mix the oats, flour, sugar and coconut” shows those four. **All the ingredients** shows the whole list, with this step's marked; **Just this step's** goes back.
- **Moving between steps:** **Next step** and **Back** at the bottom, or the → and ← keys (Space also goes on). The line under the top bar fills as you go, and the next step is shown underneath, so nothing takes you by surprise.
- **Timers:** when a step mentions a time, such as “bake for 12–15 minutes”, a **Start a timer** button appears for it. A range starts the shorter time, so you check early. **Another timer…** offers 1 minute to 1 hour for anything else. Timers sit along the bottom and keep going as you move between steps; pause or stop one with its buttons. When one finishes it flashes, says **Done** and sounds a chime; click **OK** to put it away.
- **The screen stays on** while cook mode is open, so it doesn't dim or lock while your hands are busy.
- **Leaving:** **Leave cook mode**, Escape, or **Finished** on the last step. If a timer is still going, Cookbook asks first, since leaving stops it.

## Printing a recipe

Click **Print** at the top of a recipe. Cookbook makes the page itself and shows a small Print box:

- **Printer:** the computer's default printer, or any other printer set up on it. Cookbook remembers the one you pick.
- **Copies:** click **−** and **+**.
- **Print** sends the page straight to the printer.
- **Save as PDF…** keeps the page as a PDF file wherever you choose, to email or print later.

On Windows the box has no printer or copies to choose: its button reads **Open to print**, the page opens in your PDF viewer (Microsoft Edge, unless you've chosen another), and you choose the printer and print from there with Ctrl+P.

The page is A4: the chapter and recipe number, the name, the times, serves and energy, with the main picture to the right; then the ingredients, as a table in two columns with the amounts lined up; then the method underneath, across the page. The microwave line, the cook's notes and the family's notes come last. It prints at the serves showing, so set them first for a bigger or smaller batch.

A recipe prints on one page whenever it can. If it's too long at the usual size, Cookbook makes the text a little smaller, and leaves the picture off if that's still not enough; the Print box says so. A recipe too long for one page even then prints on two or more, numbered at the foot, and the Print box says why: how many pages it needs and which part takes the most room, such as "the method, with 40 steps".

## Your cookbook file

Everything, pictures and shopping list included, is in one file ending in `.cookbook`, in the folder you chose. Copy that one file and you have the whole cookbook.

**Saving:** there is no Save button for the cookbook. Each change is saved a moment after you make it, and again when you close Cookbook. The bottom-left corner says when it last saved, such as “Saved just now”.

**Sharing between computers:** keep the file in a folder that the other computers can reach, such as a folder shared over the home network. Every computer then sees the same recipes. While a cookbook is open, a small `.cookbook.lock` file sits beside it so that two computers don't change it at once. If you open it while it's open elsewhere, Cookbook says who has it and offers:

- **Open to look only:** read the recipes, but change nothing. The safe choice.
- **Open anyway:** for when the other computer was switched off or crashed with Cookbook open, so the lock was left behind.
- **Cancel**

If the cookbook changes on another computer while you have it open, Cookbook loads those changes for you. If you'd both made changes, a bar asks whose to keep: **Load theirs, keep mine as a copy** (the safe choice) or **Save mine over theirs**.

**Backups:** each time the cookbook opens, a dated copy goes into a **Backups** folder beside it. Cookbook keeps the newest ten, plus one a month for a year. **Back up now** in Settings makes one straight away. To get something back, open a backup with **Open another…** in Settings and copy what you need. To go back to a backup entirely, close Cookbook, then copy the backup over the cookbook file.

**A new computer:** copy the `.cookbook` file across, or reach it over the network, and open it with **Open a cookbook**. No other files are needed.

## Settings

Click **Settings** at the bottom left.

| Section | What it has |
| --- | --- |
| This cookbook | Its name, shown at the top left; where the file is kept; **Save a copy…**, **Open another…**, **Make a new cookbook…** and **Close** |
| Backups | **Back up now**; **Choose the folder…** to keep backups elsewhere, such as a USB drive; **Use the folder beside the cookbook** to go back |
| Look | **Match system**, **Light** or **Dark** |
| Chapters | Rename, reorder, add and remove (see Collections and chapters) |
| Collections | Rename, add and remove |

The look, the backup folder and the list of cookbooks opened lately belong to each computer. Everything else is in the cookbook file, so it's the same everywhere.

## Problems and fixes

| What you see | What to do |
| --- | --- |
| “Windows protected your PC” | Click **More info**, then **Run anyway**. It's shown because the program isn't signed. |
| “This is a made-up cookbook to look around” | You're in the sample, which isn't kept. Open your own cookbook from Settings, or keep the sample with **Save as a cookbook…**. |
| “Open to look only, because it's open on another computer” | Close Cookbook on the other computer, then open the cookbook again here. |
| “Prep, cook and serves need whole numbers” | Type plain numbers, such as 20, or leave the box empty. |
| “Open a recipe first, then drop its pictures on it” | Open the recipe, or click Edit on it, then drop the pictures. |
| “Not saved” in the bottom-left corner | The folder may be unreachable, such as a network drive that's offline. Hover over it to see why. Reconnect the drive; Cookbook tries again every 10 seconds, so leave it open until it says Saved. |
| Scaling doesn't change a line | Put the number in the Amount box, such as 2, ½ or 2-3; words there, such as “a few”, don't scale. |
| A recipe was deleted by mistake | Open the latest backup from the Backups folder, then copy the recipe back in by hand. |
