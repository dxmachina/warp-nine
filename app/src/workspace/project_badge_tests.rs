use super::{PROJECT_BADGE_COLORS, project_color_index, project_initials};

#[test]
fn initials_come_from_the_first_and_last_words() {
    assert_eq!(project_initials("SHOTS-AND-BLOCKS").as_deref(), Some("SB"));
    assert_eq!(project_initials("AUDIOBRO MANAGER").as_deref(), Some("AM"));
    assert_eq!(
        project_initials("video-to-audio-score").as_deref(),
        Some("VS")
    );
    assert_eq!(project_initials("Spec_v1.md review").as_deref(), Some("SR"));
}

#[test]
fn a_single_word_gives_its_first_two_letters() {
    assert_eq!(project_initials("warp").as_deref(), Some("WA"));
    assert_eq!(project_initials("  PITCHY  ").as_deref(), Some("PI"));
    assert_eq!(project_initials("x").as_deref(), Some("X"));
}

#[test]
fn a_label_with_nothing_to_show_has_no_initials() {
    assert_eq!(project_initials(""), None);
    assert_eq!(project_initials("~"), None);
    assert_eq!(project_initials(" - / "), None);
}

#[test]
fn a_name_always_gets_the_same_colour() {
    let index = project_color_index("warp");
    assert!(index < PROJECT_BADGE_COLORS.len());
    assert_eq!(project_color_index("warp"), index);
    assert_eq!(project_color_index("  WARP "), index);
    // Pinned values: a change to the hash would recolour every tab.
    assert_eq!(project_color_index("warp"), 3);
    assert_eq!(project_color_index("pitchy"), 8);
}

#[test]
fn a_list_of_projects_spreads_over_the_colours() {
    let names = [
        "siai",
        "shots-and-blocks",
        "cfm",
        "daw",
        "scoring sampler",
        "expression",
        "sonore",
        "pigmode",
        "space",
        "htrk",
        "adc",
        "universe",
        "vimeo",
        "open apps",
        "light right",
        "expolio",
        "nerd",
        "folderz",
        "pitchy",
        "media",
        "fourier designer",
        "theory",
    ];
    let used: std::collections::HashSet<usize> =
        names.into_iter().map(project_color_index).collect();
    assert!(used.len() >= 8, "only {} colours used", used.len());
}
