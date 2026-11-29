//! Faults found by running the import on the real Webster 1913 text. Each
//! test fails on the importer before the fix and passes after it.
//!
//! 1. Webster prints a word's derived forms after `--` with the printer's
//!    stress marks (`Fluff"i*ness, n.`). The importer took them for idioms.
//!    A derived form is another word, and it is certainly not a phrase of
//!    the headword, so it must not be cleared as one.
//! 2. A single printed word followed only by a part of speech
//!    (`Bafflingly, adv.`) is the same shape and must be refused too.

use agentic_word_clearing::webster::import_webster;

const SYNTHETIC: &str = "*** START OF THE PROJECT GUTENBERG EBOOK 29765 ***

FLUFFY
Fluff\"y, a. [Compar. Fluffier; superl. Fluffiest.]

Defn: Pertaining to, or resembling, fluff or nap; soft and downy.

-- Fluff\"i*ness, n.

BAFFLING
Baf\"fling, a.

Defn: Confusing or puzzling.

-- Bafflingly, adv.

LANTERN
Lan\"tern, n. Etym: [F. lanterne, L. lanterna, fr. Gr.]

Defn: A case with clear sides that holds a light and keeps the wind from it.

-- Lantern fly (Zoöl.), a large insect once thought to give light.

VINE
Vine, n. Etym: [F. vigne, L. vinea a vineyard.]
(Bot.)
(a) Any woody climbing plant which bears grapes.
-- Vine beetle (Zoöl.), a beetle that eats leaves.

AVIATOR
A\"vi*a`tor, n.
(a) An experimenter in aviation.
(b) A flying machine.

GEODE
Ge\"ode, n. Etym: [F. geode, L. geodes, fr. Gr. (Min.)
(a) A nodule of stone, containing a cavity.
(b) The cavity in such a nodule.

ALIAS
A\"li*as, n. Etym: [L., otherwise, at another time.]Etym: (Law)
(a) A second or further writ.
(b) Another name; an assumed name.

STONECHAT
Stone\"chat`, n. Etym: [Stone + chat.] Etym: [So called from the clicking of pebbles.] (Zoöl.)
(a) A small European singing bird.
(b) The wheatear.

BRIGHTEN
Bright\"en, v. t. [imp. & p. p. Brightened; p. pr. & vb. n.
Brightening.]

1. To make bright or brighter.

2. To make illustrious.

BIVOUAC
Biv\"ouac, v. i. [imp. & p. p. Bivouacked (p. pr. & vb. n.
Bivouacking.] (Mil.)
(a) To watch at night or be on guard.
(b) To encamp for the night.

WINTER
Win\"ter, n. Etym: [AS. winter; akin to OFries. & D. winter, OS. &
OHG. wintar, G. winter, D. & Sw. vinter.

1. The season of the year in which the sun shines most obliquely.

2. The period of decay, old age, death, or the like.

AGRIMONY
Ag\"ri*mo*ny, n. Etym: [OE. agremoyne, L. agrimonia
for argemonia, fr. Gr. (Bot.)
(a) A genus of plants of the Rose family.
(b) Another name for it.

BAT
Bat, n. Etym: [Corrupt. from OE. back; cf. Dan. aften-
bakke] (aften evening), Sw. natt-backa to flutter.] (Zoöl.)

Defn: One of the Cheiroptera, an order of flying mammals.

IMPRIMERY
Im*prim\"er*y, n. Etym: [F. imprimerie, fr. imprimer to imprint.]
[Obs.]
(a) A print; impression.
(b) A printing establishment.

MARSUPIUM
Mar*su\"pi*um, n. Etym: [L., a pouch], (Anat. & Zoöl.)
(a) The pouch in which marsupials carry their young.

PROSENCEPHALON
Pros`en*ceph\"a*lon, n. Etym: [NL., fr. Gr. encephalon.] [Sometimes
abbreviated to proen.] (Anat.)
(a) The anterior segment of the brain.

*** END OF THE PROJECT GUTENBERG EBOOK 29765 ***
";

fn import() -> Vec<agentic_word_clearing::dict::Record> {
    import_webster(SYNTHETIC).unwrap()
}

#[test]
fn a_derived_form_with_stress_marks_is_not_an_idiom() {
    let records = import();
    let fluffy = records
        .iter()
        .find(|r| r.key == "fluffy")
        .expect("fluffy was not imported");
    assert_eq!(fluffy.senses.len(), 1, "fluffy has one definition");
    assert!(
        fluffy.idioms.is_empty(),
        "a derived form was taken for an idiom: {:?}",
        fluffy.idioms.iter().map(|i| &i.phrase).collect::<Vec<_>>()
    );
}

#[test]
fn a_single_word_with_only_a_part_of_speech_is_not_an_idiom() {
    let records = import();
    let baffling = records
        .iter()
        .find(|r| r.key == "baffling")
        .expect("baffling was not imported");
    assert!(
        baffling.idioms.is_empty(),
        "a part-of-speech note was taken for an idiom: {:?}",
        baffling.idioms.iter().map(|i| &i.phrase).collect::<Vec<_>>()
    );
}

#[test]
fn a_definition_printed_without_a_blank_line_is_not_lost() {
    let records = import();
    let vine = records
        .iter()
        .find(|r| r.key == "vine")
        .expect("vine was not imported");
    assert_eq!(vine.senses.len(), 1, "vine's definition was lost");
    assert!(
        vine.senses[0].text.contains("woody climbing plant"),
        "the definition text was taken for header: {:?}",
        vine.senses[0].text
    );
    assert!(
        vine.idioms.iter().any(|i| i.phrase == "Vine beetle"),
        "the phrase Vine beetle was lost: {:?}",
        vine.idioms.iter().map(|i| &i.phrase).collect::<Vec<_>>()
    );
}

#[test]
fn a_definition_with_no_etymology_and_no_blank_line_is_not_lost() {
    let records = import();
    let aviator = records
        .iter()
        .find(|r| r.key == "aviator")
        .expect("aviator was not imported");
    assert_eq!(aviator.senses.len(), 1, "aviator's definition was lost");
    assert!(
        aviator.senses[0].text.contains("experimenter in aviation"),
        "the definition text was taken for header: {:?}",
        aviator.senses[0].text
    );
}

#[test]
fn a_dropped_close_of_the_etymology_bracket_does_not_eat_the_definition() {
    let records = import();
    let geode = records
        .iter()
        .find(|r| r.key == "geode")
        .expect("geode was not imported");
    assert_eq!(geode.senses.len(), 1, "geode's definition was lost");
    assert!(
        geode.senses[0].text.contains("nodule of stone"),
        "the definition text was taken for derivation: {:?}",
        geode.senses[0].text
    );
}

#[test]
fn a_stray_etym_marker_does_not_discard_the_definition() {
    let records = import();
    let alias = records
        .iter()
        .find(|r| r.key == "alias" && r.pos.as_deref() == Some("n."))
        .expect("alias, n. was not imported");
    assert_eq!(alias.senses.len(), 1, "alias, n. lost its definition");
    assert!(
        alias.senses[0].text.contains("second or further writ"),
        "the definition text was taken for derivation: {:?}",
        alias.senses[0].text
    );
}

#[test]
fn a_second_etymology_does_not_discard_the_definition() {
    let records = import();
    let stonechat = records
        .iter()
        .find(|r| r.key == "stonechat")
        .expect("stonechat was not imported");
    assert_eq!(stonechat.senses.len(), 1, "stonechat lost its definition");
    assert!(
        stonechat.senses[0].text.contains("European singing bird"),
        "the definition text was taken for derivation: {:?}",
        stonechat.senses[0].text
    );
}

#[test]
fn an_inflection_bracket_is_not_taken_for_a_definition() {
    let records = import();
    let brighten = records
        .iter()
        .find(|r| r.key == "brighten")
        .expect("brighten was not imported");
    assert_eq!(brighten.senses.len(), 2, "brighten's senses are wrong");
    assert!(
        brighten.senses[0].text.starts_with("To make bright"),
        "the inflection bracket was taken for a definition: {:?}",
        brighten.senses[0].text
    );
}

#[test]
fn a_definition_after_a_closed_inflection_bracket_is_kept() {
    let records = import();
    let bivouac = records
        .iter()
        .find(|r| r.key == "bivouac")
        .expect("bivouac was not imported");
    assert_eq!(bivouac.senses.len(), 1, "bivouac lost its definition");
    assert!(
        bivouac.senses[0].text.contains("watch at night"),
        "the definition after the inflection bracket was lost: {:?}",
        bivouac.senses[0].text
    );
}

#[test]
fn an_unclosed_etymology_continuation_is_not_taken_for_a_definition() {
    let records = import();
    let winter = records
        .iter()
        .find(|r| r.key == "winter")
        .expect("winter was not imported");
    assert_eq!(winter.senses.len(), 2, "winter's senses are wrong");
    assert!(
        winter.senses[0].text.starts_with("The season"),
        "the etymology continuation was taken for a definition: {:?}",
        winter.senses[0].text
    );
    assert!(
        winter
            .derivation
            .as_deref()
            .is_some_and(|d| d.contains("AS. winter") && d.contains("OHG. wintar")),
        "the etymology was cut short: {:?}",
        winter.derivation
    );
}

#[test]
fn a_definition_after_an_etymology_continuation_is_kept() {
    let records = import();
    let agrimony = records
        .iter()
        .find(|r| r.key == "agrimony")
        .expect("agrimony was not imported");
    assert_eq!(agrimony.senses.len(), 1, "agrimony lost its definition");
    assert!(
        agrimony.senses[0].text.contains("Rose family"),
        "the definition after the etymology continuation was lost: {:?}",
        agrimony.senses[0].text
    );
}

#[test]
fn an_early_stray_bracket_in_the_etymology_is_not_a_definition() {
    let records = import();
    let bat = records
        .iter()
        .find(|r| r.key == "bat")
        .expect("bat was not imported");
    assert_eq!(bat.senses.len(), 1, "bat's senses are wrong");
    assert!(
        bat.senses[0].text.starts_with("One of the Cheiroptera"),
        "an etymology fragment was taken for a definition: {:?}",
        bat.senses[0].text
    );
}

#[test]
fn a_definition_that_starts_with_a_usage_label_is_kept() {
    let records = import();
    let imprimery = records
        .iter()
        .find(|r| r.key == "imprimery")
        .expect("imprimery was not imported");
    assert_eq!(imprimery.senses.len(), 1, "imprimery lost its definition");
    assert!(
        imprimery.senses[0].text.contains("print; impression"),
        "the definition after [Obs.] was lost: {:?}",
        imprimery.senses[0].text
    );
}

#[test]
fn a_comma_after_the_bracket_does_not_hide_the_definition() {
    let records = import();
    let marsupium = records
        .iter()
        .find(|r| r.key == "marsupium")
        .expect("marsupium was not imported");
    assert_eq!(marsupium.senses.len(), 1, "marsupium lost its definition");
    assert!(
        marsupium.senses[0].text.contains("pouch"),
        "the definition after the comma was lost: {:?}",
        marsupium.senses[0].text
    );
}

#[test]
fn a_long_bracket_note_before_the_definition_does_not_hide_it() {
    let records = import();
    let pros = records
        .iter()
        .find(|r| r.key == "prosencephalon")
        .expect("prosencephalon was not imported");
    assert_eq!(pros.senses.len(), 1, "prosencephalon lost its definition");
    assert!(
        pros.senses[0].text.contains("anterior segment"),
        "the definition after the note was lost: {:?}",
        pros.senses[0].text
    );
}

#[test]
fn a_real_phrase_of_the_word_is_still_an_idiom() {
    let records = import();
    let lantern = records
        .iter()
        .find(|r| r.key == "lantern")
        .expect("lantern was not imported");
    assert!(
        lantern.idioms.iter().any(|i| i.phrase == "Lantern fly"),
        "the phrase Lantern fly was lost: {:?}",
        lantern.idioms.iter().map(|i| &i.phrase).collect::<Vec<_>>()
    );
    assert!(
        lantern
            .idioms
            .iter()
            .all(|i| !i.phrase.contains('"') && !i.phrase.contains('*')),
        "a stress-marked form leaked in: {:?}",
        lantern.idioms.iter().map(|i| &i.phrase).collect::<Vec<_>>()
    );
}
