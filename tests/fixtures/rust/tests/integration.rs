use fixture::add;

#[test]
fn adds_from_outside() {
    assert_eq!(add(1, 2), 3);
}

#[test]
#[should_panic(expected = "overflow")]
fn overflows() {
    let _ = add(i32::MAX, 1);
}
