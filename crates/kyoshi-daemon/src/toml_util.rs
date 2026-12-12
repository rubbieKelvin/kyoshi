use toml_edit::{Item, Table, Value};

/// Sets a key, keeping the formatting of the value it replaces: the spacing and any trailing comment
/// (`port = 7878  # custom`). A fresh value would otherwise lose them.
pub fn set_value(table: &mut Table, key: &str, mut new: Value) {
    if let Some(old) = table.get(key).and_then(Item::as_value) {
        *new.decor_mut() = old.decor().clone();
    }

    table[key] = Item::Value(new);
}

#[cfg(test)]
mod tests {
    use super::*;
    use toml_edit::{DocumentMut, value};

    #[test]
    fn replacing_a_value_keeps_its_trailing_comment_and_spacing() {
        let mut doc: DocumentMut = "[overlay]\nport = 7878   # custom\nother = 1 # keep\n"
            .parse()
            .unwrap();
        let t = doc["overlay"].as_table_mut().unwrap();
        set_value(t, "port", value(9000).into_value().unwrap());
        let text = doc.to_string();
        assert!(text.contains("port = 9000   # custom"), "{text}");
        assert!(text.contains("other = 1 # keep"), "{text}");
    }

    #[test]
    fn a_new_key_is_just_added() {
        let mut doc: DocumentMut = "[a]\nx = 1\n".parse().unwrap();
        set_value(
            doc["a"].as_table_mut().unwrap(),
            "y",
            value(true).into_value().unwrap(),
        );
        assert!(doc.to_string().contains("y = true"));
    }
}
