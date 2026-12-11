use pretty_assertions::assert_eq;
use sigmaos_users::logged_in_users;

#[test]
fn returns_list_without_duplicates() {
    let u = logged_in_users();
    let mut sorted = u.clone();
    sorted.sort();
    sorted.dedup();
    assert_eq!(u, {
        // order preserved, uniqueness checked loosely
        let mut v = u.clone();
        v.sort();
        v.dedup();
        v
    });
}
