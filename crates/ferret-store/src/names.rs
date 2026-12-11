//! The in-memory name index.
//!
//! Every live file name is stored lower-case, end to end, in one byte buffer,
//! each name followed by a 0 byte. A search is a single SIMD substring scan over
//! that buffer (`memchr::memmem`), so "4471" finds "Invoice_INV-4471.pdf" with no
//! index to build or keep in sync. A query can never contain a 0 byte, so a match
//! can never run from one name into the next.

use anyhow::Result;
use memchr::memmem;
use rusqlite::Connection;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Default)]
pub struct NameIndex {
    lower: Vec<u8>,
    lower_starts: Vec<u32>,
    display: Vec<u8>,
    display_starts: Vec<u32>,
    pub ids: Vec<i64>,
    pub folder_ids: Vec<i64>,
    pub kinds: Vec<u8>,
    /// Flag bits per file (see `flags`); may be shorter than the rest, read with `flags_of`.
    pub flags: Vec<u32>,
    pub sizes: Vec<i64>,
    pub modified: Vec<i64>,
}

/// One search result: a position in the index plus how well it matched.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NameHit {
    pub index: usize,
    /// 0 whole name equals the query, 1 name starts with the first word, 2 contains.
    pub tier: u8,
}

impl NameIndex {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_capacity(files: usize) -> Self {
        Self {
            lower: Vec::with_capacity(files * 24),
            lower_starts: Vec::with_capacity(files),
            display: Vec::with_capacity(files * 24),
            display_starts: Vec::with_capacity(files),
            ids: Vec::with_capacity(files),
            folder_ids: Vec::with_capacity(files),
            kinds: Vec::with_capacity(files),
            flags: Vec::with_capacity(files),
            sizes: Vec::with_capacity(files),
            modified: Vec::with_capacity(files),
        }
    }

    pub fn load(conn: &Connection) -> Result<Self> {
        let n: i64 = conn.query_row("SELECT count(*) FROM files WHERE deleted_at IS NULL", [], |r| r.get(0))?;
        let mut index = Self::with_capacity(n as usize);
        let mut st = conn.prepare(
            "SELECT id, name, folder_id, kind, size, coalesce(modified_at, 0), flags
             FROM files WHERE deleted_at IS NULL",
        )?;
        let mut rows = st.query([])?;
        while let Some(r) = rows.next()? {
            let name: String = r.get(1)?;
            index.push(r.get(0)?, &name, r.get(2)?, r.get(3)?, r.get(4)?, r.get(5)?);
            index.flags.push(r.get::<_, i64>(6)? as u32);
        }
        Ok(index)
    }

    pub fn push(&mut self, id: i64, name: &str, folder_id: i64, kind: u8, size: i64, modified: i64) {
        self.lower_starts.push(self.lower.len() as u32);
        self.lower.extend_from_slice(name.to_lowercase().as_bytes());
        self.lower.push(0);
        self.display_starts.push(self.display.len() as u32);
        self.display.extend_from_slice(name.as_bytes());
        self.ids.push(id);
        self.folder_ids.push(folder_id);
        self.kinds.push(kind);
        self.sizes.push(size);
        self.modified.push(modified);
    }

    pub fn len(&self) -> usize {
        self.ids.len()
    }

    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Approximate memory used, in bytes.
    pub fn memory_bytes(&self) -> usize {
        self.lower.capacity()
            + self.display.capacity()
            + (self.lower_starts.capacity() + self.display_starts.capacity()) * 4
            + (self.ids.capacity() + self.folder_ids.capacity() + self.sizes.capacity() + self.modified.capacity()) * 8
            + self.kinds.capacity()
    }

    /// The name as it is on disk.
    pub fn name(&self, i: usize) -> &str {
        let start = self.display_starts[i] as usize;
        let end = self.display_starts.get(i + 1).map_or(self.display.len(), |&e| e as usize);
        // Built only from `&str`, split only at those boundaries.
        std::str::from_utf8(&self.display[start..end]).unwrap_or("")
    }

    /// The name in lower case, as UTF-8 bytes.
    pub fn flags_of(&self, i: usize) -> u32 {
        self.flags.get(i).copied().unwrap_or(0)
    }

    pub fn lower_name(&self, i: usize) -> &[u8] {
        let start = self.lower_starts[i] as usize;
        let end = self.lower_starts.get(i + 1).map_or(self.lower.len(), |&e| e as usize) - 1;
        &self.lower[start..end]
    }

    /// Every name containing all the words of `query` (any order, any case).
    /// Best first: exact name, then names starting with the first word, then
    /// shorter names, then the most recently modified.
    pub fn search(&self, query: &str, limit: usize) -> Vec<NameHit> {
        if query.trim().is_empty() {
            return Vec::new();
        }
        self.find(query, limit, |_| true).0
    }

    /// Like [`search`](Self::search), but only files for which `keep(index)` is true,
    /// and also returns how many matched in total. An empty query matches every
    /// kept file, newest first.
    pub fn find(&self, query: &str, limit: usize, keep: impl Fn(usize) -> bool) -> (Vec<NameHit>, usize) {
        let q = query.trim().to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        if limit == 0 {
            return (Vec::new(), 0);
        }
        type Key = (u8, u32, Reverse<i64>, usize);
        let mut best: BinaryHeap<Key> = BinaryHeap::with_capacity(limit.min(4096) + 1);
        let mut total = 0usize;
        let mut offer = |key: Key| {
            if best.len() < limit {
                best.push(key);
            } else if let Some(worst) = best.peek() {
                if key < *worst {
                    best.pop();
                    best.push(key);
                }
            }
        };

        if words.is_empty() {
            for i in 0..self.len() {
                if keep(i) {
                    total += 1;
                    offer((0, 0, Reverse(self.modified[i]), i));
                }
            }
            let hits = best.into_sorted_vec().into_iter().map(|k| NameHit { index: k.3, tier: 2 }).collect();
            return (hits, total);
        }
        // Scan for the longest word (the rarest, usually); check the others per name.
        let scan = *words.iter().max_by_key(|w| w.len()).expect("not empty");
        let others: Vec<memmem::Finder> = words
            .iter()
            .filter(|w| **w != scan)
            .map(|w| memmem::Finder::new(w.as_bytes()))
            .collect();
        let first = words[0].as_bytes();
        let joined = words.join(" ");
        let whole = joined.as_bytes();
        // One hit per name is enough: after a match, carry on from the next name, and walk
        // the name starts forward instead of searching them ("a" matches millions of times).
        let finder = memmem::Finder::new(scan.as_bytes());
        let mut from = 0usize;
        let mut i = 0usize;
        while let Some(off) = finder.find(&self.lower[from..]) {
            let pos = from + off;
            while i + 1 < self.lower_starts.len() && self.lower_starts[i + 1] as usize <= pos {
                i += 1;
            }
            from = self.lower_starts.get(i + 1).map_or(self.lower.len(), |&e| e as usize);
            let name = self.lower_name(i);
            if !others.iter().all(|f| f.find(name).is_some()) || !keep(i) {
                continue;
            }
            total += 1;
            // Exact name (with or without its extension), then starts-with, then contains.
            let stem = name.rsplitn(2, |&b| b == b'.').last().unwrap_or(name);
            let tier = if name == whole || (stem == whole && stem.len() < name.len()) {
                0
            } else if name.starts_with(first) {
                1
            } else {
                2
            };
            offer((tier, name.len() as u32, Reverse(self.modified[i]), i));
        }

        let hits = best
            .into_sorted_vec()
            .into_iter()
            .map(|(tier, _, _, index)| NameHit { index, tier })
            .collect();
        (hits, total)
    }

    /// Typo-tolerant fallback for when [`find`](Self::find) finds nothing:
    /// every word of 3+ letters must be within one or two edits of a word in the
    /// name (or of its start), so "invoce" finds "Invoice_4471.pdf".
    pub fn find_close(&self, query: &str, limit: usize, keep: impl Fn(usize) -> bool) -> (Vec<NameHit>, usize) {
        let q = query.trim().to_lowercase();
        let words: Vec<Vec<char>> = q.split_whitespace().map(|w| w.chars().collect()).collect();
        if words.is_empty() || words.iter().all(|w| w.len() < 3) || limit == 0 {
            return (Vec::new(), 0);
        }
        let mut hits: Vec<(u32, Reverse<i64>, usize)> = Vec::new();
        let mut total = 0;
        let short: Vec<String> = words.iter().filter(|w| w.len() < 3).map(|w| w.iter().collect()).collect();
        let long: Vec<(&Vec<char>, usize)> = words.iter().filter(|w| w.len() >= 3).map(|w| (w, if w.len() >= 8 { 2 } else { 1 })).collect();
        // The same name parts ("img", "2024", "final") repeat across millions of names:
        // work out each distinct part's distance to every word once.
        let mut memo: std::collections::HashMap<String, Vec<u8>> = std::collections::HashMap::new();
        let mut best = vec![0u8; long.len()];
        for i in 0..self.len() {
            if !keep(i) {
                continue;
            }
            let Ok(name) = std::str::from_utf8(self.lower_name(i)) else { continue };
            if !short.iter().all(|w| name.contains(w.as_str())) {
                continue;
            }
            best.iter_mut().zip(&long).for_each(|(b, (_, k))| *b = (*k + 1) as u8);
            for t in name.split(|c: char| !c.is_alphanumeric()).filter(|t| !t.is_empty()) {
                let d = match memo.get(t) {
                    Some(d) => d,
                    None => {
                        let tc: Vec<char> = t.chars().collect();
                        let d = long
                            .iter()
                            .map(|(w, k)| {
                                let full = edits(w, &tc, *k);
                                (if tc.len() > w.len() { full.min(edits(w, &tc[..w.len()], *k)) } else { full }) as u8
                            })
                            .collect();
                        memo.entry(t.to_string()).or_insert(d)
                    }
                };
                best.iter_mut().zip(d).for_each(|(b, &x)| *b = (*b).min(x));
            }
            if best.iter().zip(&long).all(|(&b, (_, k))| b as usize <= *k) {
                total += 1;
                hits.push((best.iter().map(|&b| b as u32).sum(), Reverse(self.modified[i]), i));
            }
            if memo.len() > 2_000_000 {
                memo.clear(); // bound the memory on very varied names
            }
        }
        hits.sort();
        hits.truncate(limit);
        (hits.into_iter().map(|h| NameHit { index: h.2, tier: 3 }).collect(), total)
    }

    /// How many names contain every word of `query` (no limit, no ranking).
    pub fn count(&self, query: &str) -> usize {
        if query.trim().is_empty() {
            return 0;
        }
        self.find(query, 1, |_| true).1
    }
}

/// Edit distance between `a` and `b`, giving up (returning `k + 1`) past `k`.
fn edits(a: &[char], b: &[char], k: usize) -> usize {
    if a.len().abs_diff(b.len()) > k {
        return k + 1;
    }
    let mut prev2: Vec<usize> = vec![0; b.len() + 1];
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    let mut cur = vec![0; b.len() + 1];
    for (i, ca) in a.iter().enumerate() {
        cur[0] = i + 1;
        let mut row_min = cur[0];
        for (j, cb) in b.iter().enumerate() {
            let sub = prev[j] + usize::from(ca != cb);
            cur[j + 1] = sub.min(prev[j + 1] + 1).min(cur[j] + 1);
            // Swapped neighbours ("invocie") count as one edit.
            if i > 0 && j > 0 && *ca == b[j - 1] && a[i - 1] == *cb {
                cur[j + 1] = cur[j + 1].min(prev2[j - 1] + 1);
            }
            row_min = row_min.min(cur[j + 1]);
        }
        if row_min > k {
            return k + 1;
        }
        std::mem::swap(&mut prev2, &mut prev);
        std::mem::swap(&mut prev, &mut cur);
    }
    prev[b.len()].min(k + 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn index(names: &[(&str, i64)]) -> NameIndex {
        let mut ix = NameIndex::new();
        for (n, (name, modified)) in names.iter().enumerate() {
            ix.push(n as i64 + 1, name, 1, 9, 100, *modified);
        }
        ix
    }

    fn found<'a>(ix: &'a NameIndex, q: &str) -> Vec<&'a str> {
        ix.search(q, 10).into_iter().map(|h| ix.name(h.index)).collect()
    }

    #[test]
    fn close_matches_forgive_typos() {
        let ix = index(&[("Invoice_INV-4471.pdf", 0), ("holiday.jpg", 0), ("passport scan.pdf", 0)]);
        let names = |q| ix.find_close(q, 10, |_| true).0.into_iter().map(|h| ix.name(h.index)).collect::<Vec<_>>();
        assert_eq!(names("invoce"), vec!["Invoice_INV-4471.pdf"]);
        assert_eq!(names("pasport"), vec!["passport scan.pdf"]);
        assert_eq!(names("holidya"), vec!["holiday.jpg"]);
        assert!(names("zebra").is_empty());
    }

    #[test]
    fn finds_any_part_of_a_name() {
        let ix = index(&[("Invoice_INV-4471.pdf", 0), ("holiday.jpg", 0), ("INV-1000.pdf", 0)]);
        assert_eq!(found(&ix, "4471"), vec!["Invoice_INV-4471.pdf"]);
        assert_eq!(found(&ix, "inv-"), vec!["INV-1000.pdf", "Invoice_INV-4471.pdf"]);
        assert!(found(&ix, "nothing").is_empty());
    }

    #[test]
    fn all_words_must_match_in_any_order() {
        let ix = index(&[("Team call recording.mp4", 0), ("call notes.txt", 0), ("recording.wav", 0)]);
        assert_eq!(found(&ix, "recording call"), vec!["Team call recording.mp4"]);
    }

    #[test]
    fn ranks_exact_then_prefix_then_shorter_then_newer() {
        let ix = index(&[
            ("old report final.docx", 10),
            ("report.pdf", 5),
            ("my report.pdf", 50),
            ("report", 1),
            ("new report final.docx", 20),
        ]);
        assert_eq!(
            found(&ix, "report"),
            vec!["report", "report.pdf", "my report.pdf", "new report final.docx", "old report final.docx"]
        );
    }

    #[test]
    fn a_match_never_spans_two_names() {
        let ix = index(&[("abc", 0), ("def", 0)]);
        assert!(found(&ix, "cd").is_empty());
    }

    #[test]
    fn limit_keeps_the_best() {
        let names: Vec<(String, i64)> = (0..1000).map(|i| (format!("photo {i}.jpg"), i)).collect();
        let refs: Vec<(&str, i64)> = names.iter().map(|(n, m)| (n.as_str(), *m)).collect();
        let ix = index(&refs);
        let hits = found(&ix, "photo");
        assert_eq!(hits.len(), 10);
        // Shortest names first ("photo 0.jpg" .. "photo 9.jpg"), newest first among equals.
        assert_eq!(hits[0], "photo 9.jpg");
        assert_eq!(ix.count("photo"), 1000);
    }

    #[test]
    fn filters_and_empty_query() {
        let ix = index(&[("a.pdf", 3), ("b.jpg", 2), ("c.pdf", 1), ("report.pdf", 5)]);
        let is_pdf = |i: usize| ix.lower_name(i).ends_with(b".pdf");
        let (hits, total) = ix.find("", 2, is_pdf);
        assert_eq!(total, 3);
        let names: Vec<&str> = hits.iter().map(|h| ix.name(h.index)).collect();
        assert_eq!(names, vec!["report.pdf", "a.pdf"], "newest first");
        let (hits, total) = ix.find("report", 10, is_pdf);
        assert_eq!((hits.len(), total), (1, 1));
        assert_eq!(hits[0].tier, 0, "matching the name without its extension counts as exact");
    }

    #[test]
    fn unicode_and_case() {
        let ix = index(&[("Résumé 2026.PDF", 0), ("नेपाल यात्रा.jpg", 0)]);
        assert_eq!(found(&ix, "résumé"), vec!["Résumé 2026.PDF"]);
        assert_eq!(found(&ix, "यात्रा"), vec!["नेपाल यात्रा.jpg"]);
    }
}
