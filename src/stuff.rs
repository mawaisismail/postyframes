pub struct Stuff {
    pub name: &'static str,
    pub mass: f64,
    pub bounce: f64,
    pub grip: f64,
    pub roll: f64,
}

const fn stuff(name: &'static str, mass: f64, bounce: f64, grip: f64, roll: f64) -> Stuff {
    Stuff { name, mass, bounce, grip, roll }
}

pub const ALL: [Stuff; 12] = [
    stuff("wood", 1.0, 0.35, 0.5, 0.02),
    stuff("metal", 4.0, 0.3, 0.4, 0.012),
    stuff("stone", 3.5, 0.2, 0.65, 0.015),
    stuff("glass", 2.5, 0.35, 0.35, 0.012),
    stuff("ceramic", 2.5, 0.25, 0.45, 0.015),
    stuff("plastic", 0.8, 0.42, 0.45, 0.025),
    stuff("rubber", 1.1, 0.78, 0.95, 0.03),
    stuff("paper", 0.35, 0.12, 0.5, 0.05),
    stuff("cloth", 0.25, 0.04, 0.75, 0.1),
    stuff("food", 0.7, 0.1, 0.65, 0.06),
    stuff("leather", 0.6, 0.62, 0.7, 0.035),
    stuff("air", 0.08, 0.6, 0.5, 0.03),
];

const OF: [(&str, &str); 12] = [
    ("stone", "lighthouse brick-oven"),
    ("metal", "desk-lamp key coin medal trophy gear padlock shield hammer dumbbell kettlebell soda-can frying-pan kettle microphone mic bicycle bike scooter car van truck bus street-lamp traffic-light wind-turbine rocket airplane drone telescope espresso-machine washing-machine washer shopping-cart wristwatch watch scissors bell lantern bucket ribbon lipstick ferry printing-press barber-pole wrench tap paint-tin diamond-ring sewing-machine food-truck"),
    ("wood", "chair table stool bench pencil ruler guitar chess-pawn chess-rook chess-bishop chess-queen chess-king chess-knight chess-board sailboat house shop tower brush broom door window basket tree palm pine plant deck-chair clipboard parasol campfire bird-feeder marble-run menu-board pottery-wheel"),
    ("ceramic", "cup mug pot vase bowl piggy-bank pet-bowl teapot succulent tooth"),
    ("glass", "bottle drinking-glass glass wineglass light-bulb lightbulb magnifier jar perfume dropper-bottle glasses"),
    ("plastic", "laptop phone headphones camera megaphone game-controller robot-vacuum robot-dock dice toothbrush paint-brush pump-bottle spray-bottle pill-bottle cream-jar blender globe clock surfboard watering-can turntable loudspeaker suitcase card credit-card candle lamp"),
    ("paper", "book cardboard-box box gift shopping-bag bag takeaway-cup envelope receipt calendar ticket tag price-tag"),
    ("rubber", "basketball sneaker boot tennis-racket tyre"),
    ("leather", "football"),
    ("cloth", "teddy-bear backpack sofa bed armchair sock mitten hat dress shirt flag umbrella tent yoga-mat dog cat beanie yarn t-shirt bird"),
    ("food", "loaf burger pizza ice-cream icecream donut birthday-cake cake apple cupcake croissant sushi noodles flower leaf sunflower ice-lolly bouquet bush"),
    ("air", "balloon beach-ball"),
];

pub fn find(name: &str) -> Option<&'static Stuff> {
    ALL.iter().find(|s| s.name == name)
}

pub fn of_thing(name: &str) -> Option<&'static str> {
    OF.iter().find(|o| o.1.split(' ').any(|n| n == name)).map(|o| o.0)
}

pub fn of_look(surface: Option<&str>, metal: Option<f64>, glass: bool) -> Option<&'static str> {
    match surface {
        Some("wood" | "planks") => return Some("wood"),
        Some("stone" | "marble" | "brick") => return Some("stone"),
        Some("brushed") => return Some("metal"),
        Some("crust") => return Some("food"),
        _ => {}
    }
    if glass {
        return Some("glass");
    }
    metal.filter(|m| *m > 0.5).map(|_| "metal")
}

pub fn names() -> String {
    ALL.iter().map(|s| s.name).collect::<Vec<_>>().join(", ")
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_3d_object_is_made_of_something() {
        let missing: Vec<&str> = include_str!("../assets/solids.txt").lines().filter_map(|l| l.strip_prefix("= ")).filter_map(|l| l.split('|').next()).map(str::trim).filter(|n| super::of_thing(n).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }
}
