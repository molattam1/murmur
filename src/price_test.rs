//! A two-offer, two-price factorial design. Each respondent sees all four tasks.
use crate::{
    Result,
    field::{self, OptionCard, Spec, Task},
};
use serde::{Deserialize, Serialize};

pub const EXAMPLE: &str = include_str!("../examples/helmet-price-test.json");

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PriceTest {
    pub title: String,
    pub audience: String,
    pub question: String,
    pub currency: String,
    pub offers: [Offer; 2],
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offer {
    pub name: String,
    pub description: String,
    pub low: f64,
    pub high: f64,
}

impl PriceTest {
    pub fn design(mut self) -> Result<Spec> {
        let currency = self.currency.trim().to_ascii_uppercase();
        if currency.len() != 3 || !currency.bytes().all(|b| b.is_ascii_uppercase()) {
            return Err("use a three-letter currency code such as USD".into());
        }
        for offer in &mut self.offers {
            if offer.name.trim().is_empty() || offer.description.trim().is_empty() {
                return Err("give each offer a name and a description that buyers will see".into());
            }
            for price in [&mut offer.low, &mut offer.high] {
                let cents = (*price * 100.).round();
                if !price.is_finite()
                    || !(0.01..=1_000_000.).contains(price)
                    || (cents - *price * 100.).abs() > 0.000001
                {
                    return Err(
                        "prices must be 0.01 to 1000000 with up to two decimal places".into(),
                    );
                }
                *price = cents / 100.;
            }
            if offer.low >= offer.high {
                return Err("the higher price must exceed the lower price for each offer".into());
            }
        }
        if self.offers[0]
            .name
            .trim()
            .eq_ignore_ascii_case(self.offers[1].name.trim())
        {
            return Err("use distinct names for the two offers".into());
        }
        let [a, b] = &self.offers;
        let mut tasks = Vec::new();
        for price_a in [a.low, a.high] {
            for price_b in [b.low, b.high] {
                let mut options = Vec::new();
                for (id, offer, price, features) in [
                    ("offer_a", a, price_a, vec![1., 0., price_a]),
                    ("offer_b", b, price_b, vec![0., 1., price_b]),
                ] {
                    options.push(OptionCard {
                        id: id.into(),
                        label: offer.name.trim().into(),
                        description: format!(
                            "{} · {currency} {price:.2}",
                            offer.description.trim()
                        ),
                        features,
                    });
                }
                options.push(OptionCard {
                    id: "none".into(),
                    label: "Neither offer".into(),
                    description: "I would pass on both at these prices.".into(),
                    features: vec![0., 0., 0.],
                });
                tasks.push(Task {
                    id: format!("task_{}", tasks.len() + 1),
                    options,
                });
            }
        }
        let spec = Spec {
            schema_version: 1,
            title: self.title.trim().into(),
            audience: self.audience.trim().into(),
            question: self.question.trim().into(),
            features: vec![
                "offer_a".into(),
                "offer_b".into(),
                format!("price_{currency}"),
            ],
            tasks,
        };
        field::design_id(&spec)?;
        Ok(spec)
    }
}
