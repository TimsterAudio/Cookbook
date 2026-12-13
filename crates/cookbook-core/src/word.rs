//! Reading the text of Word files, old (`.doc`, Word 97 to 2003) and new
//! (`.docx`), in pure Rust so there's nothing else to install.
//!
//! Only what an import needs comes out: the body as paragraphs and tables
//! (each table as its cells in order, each cell as its paragraphs), page
//! breaks, and the text of the page headers and footers. Formatting,
//! pictures and field codes are left behind; a field's shown result is
//! kept.

use std::io::{Cursor, Read};

/// A piece of the body, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Block {
    Para(String),
    /// A table's cells, row by row and left to right; each cell is its
    /// paragraphs.
    Table(Vec<Vec<String>>),
    /// A page or section break.
    Break,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct WordDoc {
    pub body: Vec<Block>,
    /// The text of each page header, and of each footer.
    pub headers: Vec<String>,
    pub footers: Vec<String>,
}

/// Read a Word file, `.doc` or `.docx`, telling them apart by what's in
/// them rather than by the name.
pub fn read(bytes: &[u8]) -> Result<WordDoc, String> {
    if bytes.starts_with(b"PK\x03\x04") {
        read_docx(bytes)
    } else if bytes.starts_with(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1]) {
        read_doc(bytes)
    } else {
        Err("It isn't a Word document.".into())
    }
}

// ------------------------------------------------------------ building blocks

/// Gathers paragraphs into blocks, as either reader finds them.
#[derive(Default)]
struct Builder {
    doc: WordDoc,
    /// The table being read, and the cell being read in it.
    table: Option<Vec<Vec<String>>>,
    cell: Vec<String>,
}

impl Builder {
    fn para(&mut self, text: &str) {
        self.end_table();
        self.doc.body.push(Block::Para(tidy(text)));
    }

    fn cell_para(&mut self, text: &str) {
        self.table.get_or_insert_with(Vec::new);
        self.cell.push(tidy(text));
    }

    fn end_cell(&mut self) {
        let cell = std::mem::take(&mut self.cell);
        self.table.get_or_insert_with(Vec::new).push(cell);
    }

    fn end_table(&mut self) {
        if !self.cell.is_empty() {
            self.end_cell();
        }
        if let Some(t) = self.table.take() {
            self.doc.body.push(Block::Table(t));
        }
    }

    fn page_break(&mut self) {
        self.end_table();
        if !matches!(self.doc.body.last(), Some(Block::Break) | None) {
            self.doc.body.push(Block::Break);
        }
    }

    fn finish(mut self) -> WordDoc {
        self.end_table();
        self.doc
    }
}

/// One line of text: spaces run together, line breaks kept.
fn tidy(s: &str) -> String {
    s.split('\n')
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .collect::<Vec<_>>()
        .join("\n")
        .trim_matches('\n')
        .to_string()
}

// ------------------------------------------------------------ .docx

fn read_docx(bytes: &[u8]) -> Result<WordDoc, String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes))
        .map_err(|_| "The file is damaged: it can't be opened as a Word document.")?;
    let mut part = |name: &str| -> Option<Vec<u8>> {
        let mut f = zip.by_name(name).ok()?;
        let mut out = Vec::new();
        f.read_to_end(&mut out).ok()?;
        Some(out)
    };
    let main =
        part("word/document.xml").ok_or("It isn't a Word document: there's no text in it.")?;
    let mut b = Builder::default();
    docx_body(&main, &mut b)?;
    let mut doc = b.finish();
    let names: Vec<String> = zip
        .file_names()
        .filter_map(|n| n.ok().map(|n| n.to_string()))
        .collect();
    let mut names: Vec<&String> = names
        .iter()
        .filter(|n| {
            (n.starts_with("word/header") || n.starts_with("word/footer")) && n.ends_with(".xml")
        })
        .collect();
    names.sort_by_key(|n| (n.len(), n.to_string()));
    for name in names {
        let Ok(mut f) = zip.by_name(name) else {
            continue;
        };
        let mut xml = Vec::new();
        if f.read_to_end(&mut xml).is_err() {
            continue;
        }
        let mut b = Builder::default();
        docx_body(&xml, &mut b)?;
        let text = flat_text(&b.finish().body);
        if name.starts_with("word/header") {
            doc.headers.push(text);
        } else {
            doc.footers.push(text);
        }
    }
    Ok(doc)
}

/// Every paragraph of some blocks as lines, tables included.
fn flat_text(blocks: &[Block]) -> String {
    let mut lines = Vec::new();
    for b in blocks {
        match b {
            Block::Para(p) => lines.push(p.clone()),
            Block::Table(cells) => lines.extend(cells.iter().flatten().cloned()),
            Block::Break => {}
        }
    }
    lines.retain(|l| !l.trim().is_empty());
    lines.join("\n")
}

fn docx_body(xml: &[u8], b: &mut Builder) -> Result<(), String> {
    use quick_xml::events::Event;
    let mut r = quick_xml::Reader::from_reader(xml);
    let mut buf = Vec::new();
    let mut tables = 0usize;
    let mut text = String::new();
    let mut in_t = false;
    let mut break_after = false;
    loop {
        let ev = r
            .read_event_into(&mut buf)
            .map_err(|_| "The file is damaged: its text can't be read.")?;
        match ev {
            Event::Eof => break,
            Event::Start(e) => match e.local_name().as_ref() {
                "tbl" => {
                    if tables == 0 {
                        b.end_table();
                    }
                    tables += 1;
                }
                "t" => in_t = true,
                _ => {}
            },
            Event::Empty(e) => match e.local_name().as_ref() {
                "tab" => text.push('\t'),
                "br" => {
                    let page = e
                        .try_get_attribute("w:type")
                        .ok()
                        .flatten()
                        .is_some_and(|a| &*a.value == "page");
                    if page {
                        break_after = true;
                    } else {
                        text.push('\n');
                    }
                }
                "cr" => text.push('\n'),
                "noBreakHyphen" => text.push('-'),
                "sym" => text.push('\u{F06F}'),
                "pageBreakBefore" => {
                    if tables == 0 {
                        b.page_break();
                    }
                }
                "sectPr" if tables == 0 => break_after = true,
                _ => {}
            },
            Event::Text(t) if in_t => {
                text.push_str(&t.xml_content(quick_xml::XmlVersion::Implicit1_0));
            }
            Event::GeneralRef(g) if in_t => {
                if let Ok(Some(c)) = g.resolve_char_ref() {
                    text.push(c);
                } else {
                    text.push_str(match &*g.xml_content(quick_xml::XmlVersion::Implicit1_0) {
                        "amp" => "&",
                        "lt" => "<",
                        "gt" => ">",
                        "quot" => "\"",
                        "apos" => "'",
                        _ => "",
                    });
                }
            }
            Event::End(e) => match e.local_name().as_ref() {
                "t" => in_t = false,
                "p" => {
                    let p = std::mem::take(&mut text);
                    if tables > 0 {
                        if tables == 1 {
                            b.cell_para(&p);
                        } else {
                            // A table inside a cell: its text joins the cell.
                            b.cell_para(&p);
                        }
                    } else {
                        b.para(&p);
                        if std::mem::take(&mut break_after) {
                            b.page_break();
                        }
                    }
                }
                "tc" if tables == 1 => b.end_cell(),
                "tbl" => {
                    tables = tables.saturating_sub(1);
                    if tables == 0 {
                        b.end_table();
                    }
                }
                _ => {}
            },
            _ => {}
        }
        buf.clear();
    }
    Ok(())
}

// ------------------------------------------------------------ .doc

fn u16_at(b: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(b: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?))
}

/// The characters Windows code page 1252 puts at 0x80 to 0x9F, where it
/// differs from Latin-1.
const CP1252: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8D}', 'Ž', '\u{8F}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9D}', 'ž', 'Ÿ',
];

fn cp1252(b: u8) -> char {
    match b {
        0x80..=0x9F => CP1252[(b - 0x80) as usize],
        _ => b as char,
    }
}

/// A run of text in the file: where its characters start (in characters)
/// and where its bytes are.
struct Piece {
    cp: u32,
    cp_end: u32,
    fc: u32,
    compressed: bool,
}

struct DocFile {
    word: Vec<u8>,
    pieces: Vec<Piece>,
    /// The paragraph-property bins: the file positions they start at, and
    /// their 512-byte page numbers.
    papx_fc: Vec<u32>,
    papx_pn: Vec<u32>,
}

impl DocFile {
    /// The characters from `from` to `to` (character positions), with the
    /// file position of each.
    fn chars(&self, from: u32, to: u32) -> Vec<(char, u32)> {
        let mut out = Vec::new();
        for p in &self.pieces {
            let start = from.max(p.cp);
            let end = to.min(p.cp_end);
            for cp in start..end {
                let i = cp - p.cp;
                let (c, fc) = if p.compressed {
                    let fc = p.fc + i;
                    match self.word.get(fc as usize) {
                        Some(b) => (cp1252(*b), fc),
                        None => break,
                    }
                } else {
                    let fc = p.fc + i * 2;
                    match u16_at(&self.word, fc as usize) {
                        Some(u) => (char::from_u32(u as u32).unwrap_or('\u{FFFD}'), fc),
                        None => break,
                    }
                };
                out.push((c, fc));
            }
        }
        out
    }

    /// Is the paragraph whose mark is at file position `fc` in a table,
    /// and is it the end of a row?
    fn table_flags(&self, fc: u32) -> (bool, bool) {
        let Some(bin) =
            (0..self.papx_pn.len()).find(|&i| self.papx_fc[i] <= fc && fc < self.papx_fc[i + 1])
        else {
            return (false, false);
        };
        let at = (self.papx_pn[bin] as usize & 0x3F_FFFF) * 512;
        let Some(page) = self.word.get(at..at + 512) else {
            return (false, false);
        };
        let crun = page[511] as usize;
        let Some(j) = (0..crun).find(|&j| {
            let a = u32_at(page, j * 4).unwrap_or(0);
            let b = u32_at(page, (j + 1) * 4).unwrap_or(0);
            a <= fc && fc < b
        }) else {
            return (false, false);
        };
        let off = page.get(4 * (crun + 1) + 13 * j).copied().unwrap_or(0) as usize * 2;
        if off == 0 {
            return (false, false);
        }
        let Some(&cb) = page.get(off) else {
            return (false, false);
        };
        let (start, len) = if cb != 0 {
            (off + 1, 2 * cb as usize - 1)
        } else {
            (
                off + 2,
                2 * page.get(off + 1).copied().unwrap_or(0) as usize,
            )
        };
        let Some(grpprl) = page.get(start + 2..(start + len).min(512)) else {
            return (false, false);
        };
        let (mut in_table, mut row_end) = (false, false);
        let mut i = 0;
        while i + 2 <= grpprl.len() {
            let sprm = u16_at(grpprl, i).unwrap_or(0);
            i += 2;
            let size = match sprm >> 13 {
                0 | 1 => 1,
                2 | 4 | 5 => 2,
                3 => 4,
                7 => 3,
                _ => {
                    if sprm == 0xD608 {
                        u16_at(grpprl, i).unwrap_or(0) as usize + 1
                    } else {
                        grpprl.get(i).copied().unwrap_or(0) as usize + 1
                    }
                }
            };
            let op = grpprl.get(i).copied().unwrap_or(0);
            match sprm {
                0x2416 => in_table = op != 0,
                0x2417 => row_end = op != 0,
                0x6649 => in_table |= u32_at(grpprl, i).unwrap_or(0) > 0,
                0x244B => in_table |= op != 0,
                0x244C => row_end |= op != 0,
                _ => {}
            }
            i += size;
        }
        (in_table, row_end)
    }
}

fn read_doc(bytes: &[u8]) -> Result<WordDoc, String> {
    let damaged = || "The file is damaged: it can't be read as a Word document.".to_string();
    let mut cfb = cfb::CompoundFile::open(Cursor::new(bytes)).map_err(|_| damaged())?;
    let mut word = Vec::new();
    cfb.open_stream("/WordDocument")
        .and_then(|mut s| s.read_to_end(&mut word))
        .map_err(|_| "It isn't a Word document.".to_string())?;
    if u16_at(&word, 0) != Some(0xA5EC) {
        return Err("It isn't a Word document.".into());
    }
    let n_fib = u16_at(&word, 2).ok_or_else(damaged)?;
    if n_fib < 101 {
        return Err(
            "It's from Word 95 or earlier: open it in Word and save it again to import it.".into(),
        );
    }
    let flags = u16_at(&word, 0x0A).ok_or_else(damaged)?;
    if flags & 0x0100 != 0 {
        return Err(
            "It has a password: open it in Word, take the password off, and import it again."
                .into(),
        );
    }
    let table_name = if flags & 0x0200 != 0 {
        "/1Table"
    } else {
        "/0Table"
    };
    let mut table = Vec::new();
    cfb.open_stream(table_name)
        .and_then(|mut s| s.read_to_end(&mut table))
        .map_err(|_| damaged())?;

    // The FIB: fixed part, then counts of 16-bit, 32-bit and position words.
    let csw = u16_at(&word, 32).ok_or_else(damaged)? as usize;
    let lw_at = 34 + csw * 2;
    let cslw = u16_at(&word, lw_at).ok_or_else(damaged)? as usize;
    let lw = |i: usize| -> u32 {
        if i < cslw {
            u32_at(&word, lw_at + 2 + i * 4).unwrap_or(0)
        } else {
            0
        }
    };
    let fc_at = lw_at + 2 + cslw * 4;
    let cb_fc = u16_at(&word, fc_at).ok_or_else(damaged)? as usize;
    let fclcb = |i: usize| -> (u32, u32) {
        if i < cb_fc {
            let at = fc_at + 2 + i * 8;
            (
                u32_at(&word, at).unwrap_or(0),
                u32_at(&word, at + 4).unwrap_or(0),
            )
        } else {
            (0, 0)
        }
    };
    let (ccp_text, ccp_ftn, ccp_hdd) = (lw(3), lw(4), lw(5));

    // The piece table, which says where each run of text is kept.
    let (fc_clx, lcb_clx) = fclcb(33);
    let clx = table
        .get(fc_clx as usize..(fc_clx + lcb_clx) as usize)
        .ok_or_else(damaged)?;
    let mut i = 0;
    while clx.get(i) == Some(&1) {
        i += 3 + u16_at(clx, i + 1).ok_or_else(damaged)? as usize;
    }
    if clx.get(i) != Some(&2) {
        return Err(damaged());
    }
    let lcb = u32_at(clx, i + 1).ok_or_else(damaged)? as usize;
    let plc = clx.get(i + 5..i + 5 + lcb).ok_or_else(damaged)?;
    let n = (lcb - 4) / 12;
    let mut pieces = Vec::new();
    for k in 0..n {
        let cp = u32_at(plc, k * 4).ok_or_else(damaged)?;
        let cp_end = u32_at(plc, (k + 1) * 4).ok_or_else(damaged)?;
        let raw = u32_at(plc, (n + 1) * 4 + k * 8 + 2).ok_or_else(damaged)?;
        let compressed = raw & 0x4000_0000 != 0;
        let fc = raw & 0x3FFF_FFFF;
        pieces.push(Piece {
            cp,
            cp_end,
            fc: if compressed { fc / 2 } else { fc },
            compressed,
        });
    }

    // The bins of paragraph properties, to find which paragraphs are in tables.
    let (fc_papx, lcb_papx) = fclcb(13);
    let mut papx_fc = Vec::new();
    let mut papx_pn = Vec::new();
    if let Some(plc) = table.get(fc_papx as usize..(fc_papx + lcb_papx) as usize) {
        let n = (plc.len().saturating_sub(4)) / 8;
        papx_fc = (0..=n).filter_map(|k| u32_at(plc, k * 4)).collect();
        papx_pn = (0..n)
            .filter_map(|k| u32_at(plc, (n + 1) * 4 + k * 4))
            .collect();
        if papx_fc.len() != papx_pn.len() + 1 {
            papx_fc.clear();
            papx_pn.clear();
        }
    }
    let (fc_hdd, lcb_hdd) = fclcb(11);
    let file = DocFile {
        word,
        pieces,
        papx_fc,
        papx_pn,
    };

    // The body.
    let mut b = Builder::default();
    let mut text = String::new();
    let mut fields: Vec<bool> = Vec::new(); // true while in a field's code
    let have_papx = !file.papx_pn.is_empty();
    for (c, fc) in file.chars(0, ccp_text) {
        match c {
            '\u{13}' => fields.push(true),
            '\u{14}' => {
                if let Some(f) = fields.last_mut() {
                    *f = false;
                }
            }
            '\u{15}' => {
                fields.pop();
            }
            _ if fields.iter().any(|f| *f) => {}
            '\r' | '\u{7}' => {
                let (in_table, row_end) = if have_papx {
                    file.table_flags(fc)
                } else {
                    (c == '\u{7}', false)
                };
                let p = std::mem::take(&mut text);
                if row_end {
                    // The end of a row: nothing in it.
                } else if in_table {
                    b.cell_para(&p);
                    if c == '\u{7}' {
                        b.end_cell();
                    }
                } else {
                    b.para(&p);
                }
            }
            '\u{c}' => {
                if !text.trim().is_empty() {
                    let p = std::mem::take(&mut text);
                    b.para(&p);
                }
                text.clear();
                b.page_break();
            }
            _ => push_char(&mut text, c),
        }
    }
    if !text.trim().is_empty() {
        b.para(&text);
    }
    let mut doc = b.finish();

    // Headers and footers: one story each, after the footnotes.
    let start = ccp_text + ccp_ftn;
    let cps: Vec<u32> = table
        .get(fc_hdd as usize..(fc_hdd + lcb_hdd) as usize)
        .map(|plc| {
            (0..plc.len() / 4)
                .filter_map(|k| u32_at(plc, k * 4))
                .collect()
        })
        .unwrap_or_default();
    let story = |a: u32, b: u32| -> String {
        let mut text = String::new();
        let mut fields: Vec<bool> = Vec::new();
        for (c, _) in file.chars(start + a, start + b) {
            match c {
                '\u{13}' => fields.push(true),
                '\u{14}' => {
                    if let Some(f) = fields.last_mut() {
                        *f = false;
                    }
                }
                '\u{15}' => {
                    fields.pop();
                }
                _ if fields.iter().any(|f| *f) => {}
                '\r' | '\u{7}' | '\u{c}' => text.push('\n'),
                _ => push_char(&mut text, c),
            }
        }
        tidy(&text)
            .lines()
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
            .join("\n")
    };
    if cps.len() > 7 {
        for k in 6..cps.len() - 1 {
            let s = story(cps[k], cps[k + 1].min(ccp_hdd));
            if s.is_empty() {
                continue;
            }
            match (k - 6) % 6 {
                0 | 1 | 4 => doc.headers.push(s),
                _ => doc.footers.push(s),
            }
        }
    } else if ccp_hdd > 0 {
        doc.headers.push(story(0, ccp_hdd));
    }
    Ok(doc)
}

/// Add a character of text, turning Word's special characters into
/// plain ones and leaving out pictures and marks.
fn push_char(text: &mut String, c: char) {
    match c {
        '\u{b}' => text.push('\n'),
        '\u{1e}' => text.push('-'),
        '\u{a0}' | '\t' => text.push(if c == '\t' { '\t' } else { ' ' }),
        '\u{0}'..='\u{8}' | '\u{e}'..='\u{1f}' => {}
        _ => text.push(c),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    /// A small .docx made here, with a header, a footer and a table.
    pub fn docx(header: &str, footer: &str, body: &str) -> Vec<u8> {
        let mut out = Cursor::new(Vec::new());
        let mut z = zip::ZipWriter::new(&mut out);
        let o = zip::write::SimpleFileOptions::default();
        let w = |s: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>{s}</w:body></w:document>"#
            )
        };
        let hf = |tag: &str, s: &str| {
            format!(
                r#"<?xml version="1.0"?><w:{tag} xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:p><w:r><w:t>{s}</w:t></w:r></w:p></w:{tag}>"#
            )
        };
        z.start_file("word/document.xml", o).unwrap();
        z.write_all(w(body).as_bytes()).unwrap();
        z.start_file("word/header1.xml", o).unwrap();
        z.write_all(hf("hdr", header).as_bytes()).unwrap();
        z.start_file("word/footer1.xml", o).unwrap();
        z.write_all(hf("ftr", footer).as_bytes()).unwrap();
        z.finish().unwrap();
        out.into_inner()
    }

    pub fn p(s: &str) -> String {
        format!("<w:p><w:r><w:t xml:space=\"preserve\">{s}</w:t></w:r></w:p>")
    }

    #[test]
    fn docx_paragraphs_tables_and_breaks() {
        let body = format!(
            "<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}{}</w:tc></w:tr></w:tbl>{}<w:p><w:r><w:br w:type=\"page\"/></w:r></w:p>{}",
            p("DAIRY"),
            p("2 eggs"),
            p("1 cup milk &amp; cream"),
            p("Mix  it."),
            p("Page two")
        );
        let doc = read(&docx("[7] SCONES", "Inception Monday, May 06, 2019", &body)).unwrap();
        assert_eq!(
            doc.body,
            [
                Block::Table(vec![
                    vec!["DAIRY".into()],
                    vec!["2 eggs".into(), "1 cup milk & cream".into()],
                ]),
                Block::Para("Mix it.".into()),
                Block::Para("".into()),
                Block::Break,
                Block::Para("Page two".into()),
            ]
        );
        assert_eq!(doc.headers, ["[7] SCONES"]);
        assert_eq!(doc.footers, ["Inception Monday, May 06, 2019"]);
    }

    #[test]
    fn not_word() {
        assert!(read(b"hello").is_err());
        assert!(read(b"PK\x03\x04junk").is_err());
        assert!(read(&[0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1, 0, 0]).is_err());
    }

    #[test]
    fn code_page_1252() {
        assert_eq!(cp1252(0x92), '’');
        assert_eq!(cp1252(b'A'), 'A');
        assert_eq!(cp1252(0xB0), '°');
    }
}
