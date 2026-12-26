//! Exercise the actual offline host rules without linking any network or storage code.
use ferry_integrations::{allows, authorized, compatible, preview};

fn main() {
    for line in std::io::stdin().lines().map_while(Result::ok) {
        let fields: Vec<_> = line.split_whitespace().collect();
        let [profile, effect] = fields.as_slice() else { std::process::exit(2) };
        let supported = allows(profile, effect);
        assert_eq!(supported, compatible(profile, 0, &[effect]));
        assert!(!compatible(profile, 1, &[effect]));
        for flags in 0..16 {
            assert_eq!(
                authorized(profile, effect, flags & 1 != 0, flags & 2 != 0, flags & 4 != 0, flags & 8 != 0),
                supported && flags == 15
            );
        }
        println!("{} {}", supported, preview(profile, effect));
    }
}
