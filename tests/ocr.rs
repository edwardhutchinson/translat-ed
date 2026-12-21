use translat_ed::ocr::reflow;

#[test]
fn joins_the_lines_of_a_paragraph_with_spaces() {
    assert_eq!(
        reflow("Der Blorf schläft\nunter dem Tisch."),
        "Der Blorf schläft unter dem Tisch."
    );
}

#[test]
fn keeps_paragraph_breaks() {
    assert_eq!(
        reflow("Erster Absatz,\nzwei Zeilen.\n\nZweiter Absatz."),
        "Erster Absatz, zwei Zeilen.\n\nZweiter Absatz."
    );
}

#[test]
fn joins_a_word_split_by_a_hyphen() {
    assert_eq!(reflow("Die Maß-\nnahmen wirken."), "Die Maßnahmen wirken.");
}

#[test]
fn keeps_the_hyphen_of_a_compound_before_a_capital() {
    assert_eq!(reflow("Die Ost-\nWest-Grenze"), "Die Ost-West-Grenze");
}

#[test]
fn a_lone_dash_at_a_line_end_stays_a_dash() {
    assert_eq!(reflow("Er kam -\nund ging."), "Er kam - und ging.");
}

#[test]
fn trims_spaces_and_extra_blank_lines() {
    assert_eq!(
        reflow("  Eins  \n zwei \n\n\n\nDrei\n"),
        "Eins zwei\n\nDrei"
    );
}

#[test]
fn empty_text_stays_empty() {
    assert_eq!(reflow(" \n\n "), "");
}
