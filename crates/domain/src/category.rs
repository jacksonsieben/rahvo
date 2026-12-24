//! Categories (spec 05): where the money went, or came from.
//!
//! The built-in ones are the same for everyone and live here; each user adds
//! their own beside them. A category is only a label on a transaction: what it
//! amounts to, and which plan item it counts against, is worked out when read.

use std::{
    collections::{HashMap, HashSet},
    fmt,
};

use uuid::Uuid;

use crate::{
    flow::Flow,
    month::{
        period::Period,
        plan::{PlanItem, PlanItemType},
    },
};

/// Which transactions a category can label. It never changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryKind {
    Expense,
    Income,
}

impl CategoryKind {
    pub const ALL: [Self; 2] = [Self::Expense, Self::Income];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Expense => "expense",
            Self::Income => "income",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|kind| kind.as_str() == value)
    }

    /// The kind a transaction takes; `None` when no category explains it: a
    /// transfer, a saving, an ignored one.
    pub fn of(flow: Flow) -> Option<Self> {
        match flow {
            Flow::Expense => Some(Self::Expense),
            Flow::Income => Some(Self::Income),
            Flow::Transfer | Flow::Saving | Flow::Ignored => None,
        }
    }

    /// The kind a plan item covers. A saving isn't spending, so it covers none.
    pub fn covered_by(item: PlanItemType) -> Option<Self> {
        match item {
            PlanItemType::Fixed | PlanItemType::Variable => Some(Self::Expense),
            PlanItemType::ExpectedIncome => Some(Self::Income),
            PlanItemType::Saving => None,
        }
    }
}

/// The shape a category is drawn with. A child is drawn with its parent's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    Square,
    Triangle,
    Quarter,
    Vbar,
    Circle,
    Half,
    Ring,
    Bar,
}

impl Mark {
    pub const ALL: [Self; 8] = [
        Self::Square,
        Self::Triangle,
        Self::Quarter,
        Self::Vbar,
        Self::Circle,
        Self::Half,
        Self::Ring,
        Self::Bar,
    ];

    /// The value stored and sent.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Square => "square",
            Self::Triangle => "triangle",
            Self::Quarter => "quarter",
            Self::Vbar => "vbar",
            Self::Circle => "circle",
            Self::Half => "half",
            Self::Ring => "ring",
            Self::Bar => "bar",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mark| mark.as_str() == value)
    }
}

/// The languages the built-in names are in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Language {
    #[default]
    English,
    BrazilianPortuguese,
}

impl Language {
    /// From a language tag (`pt-BR`). English for one Rahvo has no names in.
    pub fn of(tag: &str) -> Self {
        match tag.split(['-', '_']).next() {
            Some(language) if language.eq_ignore_ascii_case("pt") => Self::BrazilianPortuguese,
            _ => Self::English,
        }
    }
}

/// A category Rahvo defines, the same for every user.
#[derive(Debug, PartialEq, Eq)]
pub struct BuiltIn {
    /// Stable: never changed, never removed.
    pub key: &'static str,
    pub kind: CategoryKind,
    pub parent: Option<&'static str>,
    pub mark: Mark,
    en: &'static str,
    pt: &'static str,
}

impl BuiltIn {
    pub fn name(&self, language: Language) -> &'static str {
        match language {
            Language::English => self.en,
            Language::BrazilianPortuguese => self.pt,
        }
    }

    pub fn find(key: &str) -> Option<&'static Self> {
        BUILT_IN.iter().find(|category| category.key == key)
    }
}

const fn top(
    kind: CategoryKind,
    key: &'static str,
    mark: Mark,
    en: &'static str,
    pt: &'static str,
) -> BuiltIn {
    BuiltIn {
        key,
        kind,
        parent: None,
        mark,
        en,
        pt,
    }
}

const fn child(of: &BuiltIn, key: &'static str, en: &'static str, pt: &'static str) -> BuiltIn {
    BuiltIn {
        key,
        kind: of.kind,
        parent: Some(of.key),
        mark: of.mark,
        en,
        pt,
    }
}

use CategoryKind::{Expense, Income};

const HOUSING: BuiltIn = top(Expense, "housing", Mark::Square, "Housing", "Moradia");
const TRANSPORT: BuiltIn = top(Expense, "transport", Mark::Vbar, "Transport", "Transporte");
const SHOPPING: BuiltIn = top(Expense, "shopping", Mark::Half, "Shopping", "Compras");
const LEISURE: BuiltIn = top(Expense, "leisure", Mark::Ring, "Leisure", "Lazer");
const BILLS: BuiltIn = top(
    Expense,
    "bills",
    Mark::Bar,
    "Bills and fees",
    "Contas e tarifas",
);
const OTHER_INCOME: BuiltIn = top(
    Income,
    "other_income",
    Mark::Ring,
    "Other income",
    "Outras receitas",
);

/// Every built-in category, each parent before its children. The list only
/// grows.
#[rustfmt::skip]
pub static BUILT_IN: [BuiltIn; 29] = [
    HOUSING,
    child(&HOUSING, "rent", "Rent", "Aluguel"),
    child(&HOUSING, "utilities", "Utilities", "Contas da casa"),
    child(&HOUSING, "home", "Home", "Casa"),
    top(Expense, "groceries", Mark::Triangle, "Groceries", "Mercado"),
    top(Expense, "eating_out", Mark::Quarter, "Eating out", "Comer fora"),
    TRANSPORT,
    child(&TRANSPORT, "fuel", "Fuel", "Combustível"),
    child(&TRANSPORT, "public_transport", "Public transport", "Transporte público"),
    child(&TRANSPORT, "car", "Car", "Carro"),
    top(Expense, "health", Mark::Circle, "Health", "Saúde"),
    SHOPPING,
    child(&SHOPPING, "clothes", "Clothes", "Roupas"),
    child(&SHOPPING, "electronics", "Electronics", "Eletrônicos"),
    LEISURE,
    child(&LEISURE, "subscriptions", "Subscriptions", "Assinaturas"),
    child(&LEISURE, "travel", "Travel", "Viagens"),
    BILLS,
    child(&BILLS, "phone_internet", "Phone and internet", "Telefone e internet"),
    child(&BILLS, "bank_fees", "Bank fees", "Tarifas bancárias"),
    child(&BILLS, "insurance", "Insurance", "Seguros"),
    child(&BILLS, "taxes", "Taxes", "Impostos"),
    top(Expense, "education", Mark::Square, "Education", "Educação"),
    top(Expense, "gifts", Mark::Triangle, "Gifts and donations", "Presentes e doações"),
    top(Income, "salary", Mark::Circle, "Salary", "Salário"),
    OTHER_INCOME,
    child(&OTHER_INCOME, "state_refunds", "Refunds from the state", "Restituições do governo"),
    child(&OTHER_INCOME, "interest", "Interest", "Juros"),
    child(&OTHER_INCOME, "sales", "Sales", "Vendas"),
];

/// Which category: a built-in one by its key, or one of the user's.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CategoryId {
    BuiltIn(&'static str),
    Own(Uuid),
}

impl CategoryId {
    /// From how it is written in the API: a built-in key or a uuid. That it is
    /// one of the user's is still to be checked.
    pub fn parse(value: &str) -> Option<Self> {
        match BuiltIn::find(value) {
            Some(category) => Some(Self::BuiltIn(category.key)),
            None => value.parse().ok().map(Self::Own),
        }
    }

    pub fn own(self) -> Option<Uuid> {
        match self {
            Self::Own(id) => Some(id),
            Self::BuiltIn(_) => None,
        }
    }

    pub fn key(self) -> Option<&'static str> {
        match self {
            Self::BuiltIn(key) => Some(key),
            Self::Own(_) => None,
        }
    }
}

impl fmt::Display for CategoryId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::BuiltIn(key) => f.write_str(key),
            Self::Own(id) => id.fmt(f),
        }
    }
}

/// Where the children of a merged category go.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChildrenGo {
    #[default]
    TopLevel,
    /// Under the category it was merged into.
    UnderTarget,
}

/// "It is the same as that one."
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Merged {
    pub into: CategoryId,
    pub children: ChildrenGo,
}

/// One of the user's own categories.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Own {
    pub id: Uuid,
    pub name: String,
    pub kind: CategoryKind,
    /// The one it was put inside. [`Categories::parent`] is the one it is in,
    /// after merges.
    pub parent: Option<CategoryId>,
    pub mark: Mark,
    pub archived: bool,
    /// Merged categories stay archived. What points at one counts as the one it
    /// was merged into, so undoing a merge is only forgetting this.
    pub merged: Option<Merged>,
}

/// Why a change to the categories is refused. Each has a stable code the app
/// translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    NotFound,
    BuiltIn,
    NameTaken,
    ParentInvalid,
    HasChildren,
    MergeInvalid,
    WrongKind,
}

impl Refused {
    /// The error code the API answers, stable snake_case.
    pub fn code(self) -> &'static str {
        match self {
            Self::NotFound => "not_found",
            Self::BuiltIn => "category_built_in",
            Self::NameTaken => "category_name_taken",
            Self::ParentInvalid => "category_parent_invalid",
            Self::HasChildren => "category_has_children",
            Self::MergeInvalid => "category_merge_invalid",
            Self::WrongKind => "category_wrong_kind",
        }
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::NotFound => "No such category",
            Self::BuiltIn => "Rahvo's own categories can only be hidden",
            Self::NameTaken => "There is already a category with this name here",
            Self::ParentInvalid => {
                "A category goes inside a top-level one of the same kind that isn't archived"
            }
            Self::HasChildren => "A category with children stays at the top level",
            Self::MergeInvalid => {
                "A category is merged into another one of the same kind that isn't archived"
            }
            Self::WrongKind => "This transaction takes no category of that kind",
        }
    }
}

/// Every category a user has: the built-in ones and their own.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Categories {
    pub own: Vec<Own>,
    /// The keys of the built-in ones the user hid.
    pub hidden: HashSet<&'static str>,
}

impl Categories {
    pub fn find(&self, id: Uuid) -> Option<&Own> {
        self.own.iter().find(|own| own.id == id)
    }

    /// Built-in ones first, then the user's, in the order they are kept.
    pub fn ids(&self) -> impl Iterator<Item = CategoryId> + '_ {
        BUILT_IN
            .iter()
            .map(|category| CategoryId::BuiltIn(category.key))
            .chain(self.own.iter().map(|own| CategoryId::Own(own.id)))
    }

    fn merged(&self, id: CategoryId) -> Option<Merged> {
        self.find(id.own()?)?.merged
    }

    /// The category `id` counts as, after merges.
    pub fn resolve(&self, mut id: CategoryId) -> CategoryId {
        // A merge goes into a category that isn't merged, so there is no way
        // round; the bound only makes sure of it.
        for _ in 0..=self.own.len() {
            match self.merged(id) {
                Some(merged) => id = merged.into,
                None => break,
            }
        }
        id
    }

    /// `None` when the user has no such category.
    pub fn kind(&self, id: CategoryId) -> Option<CategoryKind> {
        match id {
            CategoryId::BuiltIn(key) => BuiltIn::find(key).map(|category| category.kind),
            CategoryId::Own(id) => self.find(id).map(|own| own.kind),
        }
    }

    pub fn name(&self, id: CategoryId, language: Language) -> Option<&str> {
        match id {
            CategoryId::BuiltIn(key) => BuiltIn::find(key).map(|category| category.name(language)),
            CategoryId::Own(id) => self.find(id).map(|own| own.name.as_str()),
        }
    }

    /// The one `id` is inside of, after merges.
    pub fn parent(&self, id: CategoryId) -> Option<CategoryId> {
        let own = match id {
            CategoryId::BuiltIn(key) => {
                return BuiltIn::find(key)?.parent.map(CategoryId::BuiltIn);
            }
            CategoryId::Own(id) => self.find(id)?,
        };
        let mut parent = own.parent?;
        for _ in 0..=self.own.len() {
            match self.merged(parent) {
                None => break,
                Some(Merged {
                    children: ChildrenGo::TopLevel,
                    ..
                }) => return None,
                Some(Merged { into, .. }) => parent = into,
            }
        }
        Some(parent)
    }

    /// A child is drawn with its parent's mark.
    pub fn mark(&self, id: CategoryId) -> Option<Mark> {
        match self.parent(id).unwrap_or(id) {
            CategoryId::BuiltIn(key) => BuiltIn::find(key).map(|category| category.mark),
            CategoryId::Own(id) => self.find(id).map(|own| own.mark),
        }
    }

    pub fn children(&self, of: CategoryId) -> impl Iterator<Item = CategoryId> + '_ {
        // One that was merged away is no child any more.
        self.ids()
            .filter(move |id| self.merged(*id).is_none() && self.parent(*id) == Some(of))
    }

    /// Hidden by the user, itself or with the built-in one it is inside of.
    pub fn is_hidden(&self, id: CategoryId) -> bool {
        id.key().is_some_and(|key| {
            self.hidden.contains(key)
                || BuiltIn::find(key)
                    .and_then(|category| category.parent)
                    .is_some_and(|parent| self.hidden.contains(parent))
        })
    }

    pub fn is_archived(&self, id: CategoryId) -> bool {
        id.own()
            .and_then(|id| self.find(id))
            .is_some_and(|own| own.archived)
    }

    /// The category a transaction counts in: the one it was given, unless what
    /// the transaction is takes none, or one of the other kind.
    pub fn counted(&self, given: CategoryId, flow: Flow) -> Option<CategoryId> {
        let id = self.resolve(given);
        (self.kind(id)? == CategoryKind::of(flow)?).then_some(id)
    }

    /// `id` and, when it is a parent, its children: what a filter by it shows.
    pub fn family(&self, id: CategoryId) -> HashSet<CategoryId> {
        self.children(id).chain([id]).collect()
    }

    /* ---------------------------------------------------------- changes */

    /// Whether the user can call a category `name` where it is, inside `parent`.
    pub fn check_name(
        &self,
        name: &str,
        parent: Option<CategoryId>,
        language: Language,
        except: Option<Uuid>,
    ) -> Result<(), Refused> {
        let same = |other: &str| other.to_lowercase() == name.to_lowercase();
        let taken = BUILT_IN
            .iter()
            .any(|category| same(category.name(language)))
            || self.own.iter().any(|own| {
                Some(own.id) != except
                    && same(&own.name)
                    && self.parent(CategoryId::Own(own.id)) == parent
            });
        if taken {
            Err(Refused::NameTaken)
        } else {
            Ok(())
        }
    }

    /// Whether a category called `name` can be put inside `parent`: a new one,
    /// or the user's own `moving`.
    pub fn check_place(
        &self,
        name: &str,
        kind: CategoryKind,
        parent: Option<CategoryId>,
        language: Language,
        moving: Option<Uuid>,
    ) -> Result<(), Refused> {
        if let Some(parent) = parent {
            let fits = self.kind(parent) == Some(kind)
                && self.parent(parent).is_none()
                && !self.is_archived(parent)
                && moving.is_none_or(|id| parent != CategoryId::Own(id));
            if !fits {
                return Err(Refused::ParentInvalid);
            }
            if moving.is_some_and(|id| self.children(CategoryId::Own(id)).next().is_some()) {
                return Err(Refused::HasChildren);
            }
        }
        self.check_name(name, parent, language, moving)
    }

    /// Whether the user's own `source` can be merged into `target`.
    pub fn check_merge(
        &self,
        source: Uuid,
        merged: Merged,
        language: Language,
    ) -> Result<(), Refused> {
        let own = self.find(source).ok_or(Refused::NotFound)?;
        let target = merged.into;
        let kind = self.kind(target).ok_or(Refused::NotFound)?;
        let children: Vec<CategoryId> = self.children(CategoryId::Own(source)).collect();
        let fits = kind == own.kind
            && own.merged.is_none()
            && target != CategoryId::Own(source)
            && !self.is_archived(target)
            // One level: nothing goes under a child.
            && (children.is_empty()
                || merged.children == ChildrenGo::TopLevel
                || self.parent(target).is_none());
        if !fits {
            return Err(Refused::MergeInvalid);
        }
        let place = match merged.children {
            ChildrenGo::TopLevel => None,
            ChildrenGo::UnderTarget => Some(target),
        };
        for child in children {
            let name = self.name(child, language).unwrap_or_default();
            self.check_name(name, place, language, child.own())?;
        }
        Ok(())
    }

    /* --------------------------------------------------------- the plan */

    /// Which plan item covers each category in `period`.
    pub fn coverage(&self, plan: &[PlanItem], period: &Period) -> Coverage {
        let mut direct = HashMap::new();
        let mut merged = HashMap::new();
        for item in plan {
            let Some(version) = item.in_period(period) else {
                continue;
            };
            for &given in &version.categories {
                let id = self.resolve(given);
                let found = if id == given {
                    &mut direct
                } else {
                    &mut merged
                };
                found.entry(id).or_insert(item.id);
            }
        }
        // What the target of a merge had before stands.
        merged.extend(direct);
        Coverage(merged)
    }

    /// The categories of a version as they count now: merges followed, without
    /// one another item already covers by itself.
    pub fn covered_now(&self, plan: &[PlanItem], item: Uuid, version: usize) -> Vec<CategoryId> {
        let Some(this) = plan.iter().find(|other| other.id == item) else {
            return Vec::new();
        };
        let mut now = Vec::new();
        for &given in &this.versions[version].categories {
            let id = self.resolve(given);
            let elsewhere = id != given
                && plan.iter().filter(|other| other.id != item).any(|other| {
                    (0..other.versions.len()).any(|at| {
                        overlap(this, version, other, at)
                            && other.versions[at].categories.contains(&id)
                    })
                });
            if !elsewhere && !now.contains(&id) {
                now.push(id);
            }
        }
        now
    }

    /// The categories of `item` that another item covers at the same time, and
    /// that item. Covering a parent covers its children.
    pub fn covered_twice(&self, plan: &[PlanItem], item: Uuid) -> HashSet<(CategoryId, Uuid)> {
        let mut twice = HashSet::new();
        let Some(this) = plan.iter().find(|other| other.id == item) else {
            return twice;
        };
        for (at, version) in this.versions.iter().enumerate() {
            for other in plan.iter().filter(|other| other.id != item) {
                for (other_at, other_version) in other.versions.iter().enumerate() {
                    if !overlap(this, at, other, other_at) {
                        continue;
                    }
                    for id in version.categories.iter().map(|id| self.resolve(*id)) {
                        let meets = other_version.categories.iter().any(|theirs| {
                            let theirs = self.resolve(*theirs);
                            theirs == id
                                || self.parent(theirs) == Some(id)
                                || self.parent(id) == Some(theirs)
                        });
                        if meets {
                            twice.insert((id, other.id));
                        }
                    }
                }
            }
        }
        twice
    }
}

/// Whether two versions of two items hold at the same time.
fn overlap(a: &PlanItem, at: usize, b: &PlanItem, other: usize) -> bool {
    let until = |item: &PlanItem, at: usize| {
        let from = item.versions[at].applies_from;
        item.versions
            .iter()
            .map(|version| version.applies_from)
            .filter(|next| *next > from)
            .min()
    };
    let (this, that) = (&a.versions[at], &b.versions[other]);
    this.active
        && that.active
        && until(a, at).is_none_or(|end| that.applies_from < end)
        && until(b, other).is_none_or(|end| this.applies_from < end)
}

/// Which plan item covers each category in one period.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Coverage(HashMap<CategoryId, Uuid>);

impl Coverage {
    /// The item a category counts against: the one that covers it, else the one
    /// that covers its parent.
    pub fn item(&self, categories: &Categories, id: CategoryId) -> Option<Uuid> {
        self.0.get(&id).copied().or_else(|| {
            categories
                .parent(id)
                .and_then(|parent| self.0.get(&parent).copied())
        })
    }
}

#[cfg(test)]
#[path = "category_tests.rs"]
mod tests;
