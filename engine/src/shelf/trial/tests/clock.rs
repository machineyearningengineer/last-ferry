#[test]
fn a_read_on_another_edition_survives_undo_even_after_a_clock_jump() {
    super::reads_on(&[(0, 0, 1)], 3, true, &[(1, 0, 1)], &[(0, 0, 1)]);
}
