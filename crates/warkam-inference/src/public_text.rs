//! Incremental cleanup shared by live output, completed replies and context replay.
//! A possible delimiter stays pending so a reconnect never sees half of a tag.

const MARKERS: &[&str] = &[
    "[end of text]",
    "<untrusted_data>",
    "</untrusted_data>",
    "<|eot_id|>",
    "<|im_end|>",
];
const OPEN: &str = "<untrusted_data ";

#[derive(Default)]
pub(crate) struct PublicText {
    text: String,
    pending: String,
}

impl PublicText {
    pub(crate) fn push(&mut self, delta: &str) {
        for ch in delta.chars() {
            if self.pending.is_empty() && !matches!(ch, '[' | '<') {
                self.text.push(ch);
                continue;
            }
            self.pending.push(ch);
            if MARKERS.contains(&self.pending.as_str()) {
                self.pending.clear();
                continue;
            }
            if self.pending.starts_with(OPEN) && self.pending.len() <= 1024 {
                if ch == '>' {
                    self.pending.clear();
                    continue;
                }
                if !matches!(ch, '\n' | '\r' | '<') {
                    continue;
                }
            }
            if MARKERS.iter().any(|m| m.starts_with(&self.pending)) {
                continue;
            }
            // An ordinary comparison or Markdown bracket may precede a real marker.
            let keep = usize::from(matches!(ch, '[' | '<'));
            let end = self.pending.len() - keep;
            self.text.push_str(&self.pending[..end]);
            self.pending.clear();
            if keep != 0 {
                self.pending.push(ch);
            }
        }
    }

    pub(crate) fn finish(&mut self) {
        self.text.push_str(&self.pending);
        self.pending.clear();
    }

    pub(crate) fn visible(&self) -> &str {
        self.text.trim()
    }
}

pub fn clean_public_text(raw: &str) -> String {
    let mut clean = PublicText::default();
    clean.push(raw);
    clean.finish();
    clean.visible().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_split_preserves_public_text() {
        let raw =
            "Δ <untrusted_data source=\"worker\">blue</untrusted_data> is a color. [end of text]";
        for split in raw.char_indices().map(|(i, _)| i) {
            let mut view = PublicText::default();
            view.push(&raw[..split]);
            let first = view.visible().to_owned();
            view.push(&raw[split..]);
            view.finish();
            assert!(view.visible().starts_with(&first));
            assert_eq!(view.visible(), "Δ blue is a color.");
        }
        assert_eq!(clean_public_text(raw), "Δ blue is a color.");
    }

    #[test]
    fn preserves_real_markup_and_incomplete_literals() {
        let raw = "<p>alpha</p>\n[1] 2 < 4\n<untrusted_database>ok</untrusted_database>\n[end";
        assert_eq!(clean_public_text(raw), raw);
        assert_eq!(
            clean_public_text("Blue [end of text]\nGreen"),
            "Blue \nGreen"
        );
        assert!(clean_public_text("</untrusted_data>").is_empty());
    }
}
