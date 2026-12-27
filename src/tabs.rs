use iced::widget::pane_grid::{self, Axis, Configuration, Direction, Node, Pane, Split};

/// Pestañas abiertas; siempre hay al menos una.
pub struct Tabs<T> {
    tabs: Vec<Tab<T>>,
    active: usize,
}

/// Una pestaña con sus paneles; siempre tiene al menos uno.
pub struct Tab<T> {
    panes: pane_grid::State<T>,
    focus: Pane,
    /// Nombre que le ha puesto el usuario.
    name: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Closed {
    Pane,
    /// Era el último panel: ya no queda nada que mostrar.
    Last,
}

impl<T> Tab<T> {
    fn new(content: T) -> Self {
        let (panes, focus) = pane_grid::State::new(content);
        Self {
            panes,
            focus,
            name: None,
        }
    }

    /// Una pestaña ya dividida, con el foco en el panel que ocupa ese puesto.
    pub fn restore(panes: Configuration<T>, focus: usize, name: Option<String>) -> Option<Self> {
        let panes = pane_grid::State::with_configuration(panes);
        let order = order(panes.layout());
        let focus = *order.get(focus).or(order.first())?;
        Some(Self { panes, focus, name })
    }

    /// Resume cómo está dividida, de los paneles hacia fuera.
    pub fn fold<R>(
        &self,
        pane: &impl Fn(Option<&T>) -> R,
        split: &impl Fn(Axis, f32, R, R) -> R,
    ) -> R {
        self.fold_node(self.panes.layout(), pane, split)
    }

    fn fold_node<R>(
        &self,
        node: &Node,
        pane: &impl Fn(Option<&T>) -> R,
        split: &impl Fn(Axis, f32, R, R) -> R,
    ) -> R {
        match node {
            Node::Pane(id) => pane(self.panes.get(*id)),
            Node::Split {
                axis, ratio, a, b, ..
            } => split(
                *axis,
                *ratio,
                self.fold_node(a, pane, split),
                self.fold_node(b, pane, split),
            ),
        }
    }

    /// Puesto del panel con el foco, contando desde arriba a la izquierda.
    pub fn focus_index(&self) -> usize {
        order(self.panes.layout())
            .iter()
            .position(|pane| *pane == self.focus)
            .unwrap_or(0)
    }

    pub fn panes(&self) -> &pane_grid::State<T> {
        &self.panes
    }

    pub fn name(&self) -> Option<&str> {
        self.name.as_deref()
    }

    /// Si solo se muestra un panel, aunque haya más.
    pub fn is_maximized(&self) -> bool {
        self.panes.maximized().is_some()
    }

    pub fn focus(&self) -> Pane {
        self.focus
    }

    pub fn focused(&self) -> Option<&T> {
        self.panes.get(self.focus)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.panes.iter().map(|(_, content)| content)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.panes.iter_mut().map(|(_, content)| content)
    }

    /// Un nombre vacío devuelve el título automático.
    pub fn rename(&mut self, name: &str) {
        let name = name.trim();
        self.name = (!name.is_empty()).then(|| name.to_owned());
    }

    pub fn toggle_maximize(&mut self) {
        if self.is_maximized() {
            self.panes.restore();
        } else if self.panes.len() > 1 {
            self.panes.maximize(self.focus);
        }
    }
}

impl<T> Tabs<T> {
    pub fn new(content: T) -> Self {
        Self {
            tabs: vec![Tab::new(content)],
            active: 0,
        }
    }

    /// `None` si no hay ninguna pestaña.
    pub fn restore(tabs: Vec<Tab<T>>, active: usize) -> Option<Self> {
        let active = active.min(tabs.len().checked_sub(1)?);
        Some(Self { tabs, active })
    }

    pub fn all(&self) -> &[Tab<T>] {
        &self.tabs
    }

    pub fn active_index(&self) -> usize {
        self.active
    }

    pub fn active(&self) -> &Tab<T> {
        &self.tabs[self.active]
    }

    pub fn active_mut(&mut self) -> &mut Tab<T> {
        &mut self.tabs[self.active]
    }

    pub fn focused_mut(&mut self) -> Option<&mut T> {
        let tab = self.active_mut();
        tab.panes.get_mut(tab.focus)
    }

    pub fn iter(&self) -> impl Iterator<Item = &T> {
        self.tabs.iter().flat_map(Tab::iter)
    }

    pub fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.tabs.iter_mut().flat_map(Tab::iter_mut)
    }

    /// Abre una pestaña junto a la actual y pasa a ella.
    pub fn open(&mut self, content: T) {
        self.active += 1;
        self.tabs.insert(self.active, Tab::new(content));
    }

    pub fn select(&mut self, index: usize) {
        if index < self.tabs.len() {
            self.active = index;
        }
    }

    pub fn select_next(&mut self) {
        self.active = (self.active + 1) % self.tabs.len();
    }

    pub fn select_previous(&mut self) {
        self.active = (self.active + self.tabs.len() - 1) % self.tabs.len();
    }

    /// Lleva la pestaña actual a otra posición.
    pub fn move_active(&mut self, index: usize) {
        if index < self.tabs.len() {
            let tab = self.tabs.remove(self.active);
            self.tabs.insert(index, tab);
            self.active = index;
        }
    }

    pub fn split(&mut self, axis: Axis, content: T) {
        let tab = self.active_mut();
        if let Some((pane, _)) = tab.panes.split(axis, tab.focus, content) {
            tab.focus = pane;
        }
    }

    pub fn focus(&mut self, pane: Pane) {
        let tab = self.active_mut();
        if tab.panes.get(pane).is_some() {
            tab.focus = pane;
        }
    }

    pub fn focus_adjacent(&mut self, direction: Direction) {
        let tab = self.active_mut();
        if let Some(pane) = tab.panes.adjacent(tab.focus, direction) {
            tab.focus = pane;
            if tab.is_maximized() {
                tab.panes.maximize(pane);
            }
        }
    }

    pub fn resize(&mut self, split: Split, ratio: f32) {
        self.active_mut().panes.resize(split, ratio);
    }

    pub fn close_focused(&mut self) -> Closed {
        self.close_pane(self.active, self.active().focus)
    }

    pub fn close_tab(&mut self, index: usize) -> Closed {
        if self.tabs.len() == 1 {
            return Closed::Last;
        }
        if index < self.tabs.len() {
            self.tabs.remove(index);
            if index < self.active || self.active == self.tabs.len() {
                self.active -= 1;
            }
        }
        Closed::Pane
    }

    /// Cierra el panel cuyo contenido cumple la condición, si lo hay.
    pub fn close_where(&mut self, matches: impl Fn(&T) -> bool) -> Closed {
        let found = self.tabs.iter().enumerate().find_map(|(index, tab)| {
            let (pane, _) = tab.panes.iter().find(|(_, content)| matches(content))?;
            Some((index, *pane))
        });
        match found {
            Some((index, pane)) => self.close_pane(index, pane),
            None => Closed::Pane,
        }
    }

    fn close_pane(&mut self, index: usize, pane: Pane) -> Closed {
        let tab = &mut self.tabs[index];
        match tab.panes.close(pane) {
            Some((_, sibling)) => {
                if tab.focus == pane {
                    tab.focus = sibling;
                }
                if tab.panes.len() == 1 {
                    tab.panes.restore();
                }
                Closed::Pane
            }
            None => self.close_tab(index),
        }
    }
}

fn order(node: &Node) -> Vec<Pane> {
    match node {
        Node::Pane(pane) => vec![*pane],
        Node::Split { a, b, .. } => [order(a), order(b)].concat(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn describe(tab: &Tab<char>) -> String {
        tab.fold(
            &|pane| pane.copied().unwrap_or('?').to_string(),
            &|axis, ratio, a, b| {
                let sign = if axis == Axis::Vertical { '|' } else { '/' };
                format!("({a}{sign}{ratio}{b})")
            },
        )
    }

    #[test]
    fn a_restored_tab_keeps_its_panes_and_focus() {
        let split = |axis, ratio, a, b| Configuration::Split {
            axis,
            ratio,
            a: Box::new(a),
            b: Box::new(b),
        };
        let right = split(
            Axis::Horizontal,
            0.25,
            Configuration::Pane('b'),
            Configuration::Pane('c'),
        );
        let panes = split(Axis::Vertical, 0.5, Configuration::Pane('a'), right);
        let tab = Tab::restore(panes, 2, None).unwrap();

        assert_eq!(describe(&tab), "(a|0.5(b/0.25c))");
        assert_eq!(tab.focused(), Some(&'c'));
        assert_eq!(tab.focus_index(), 2);
    }

    #[test]
    fn a_wrong_active_tab_falls_back_to_the_last_one() {
        let tabs = Tabs::restore(vec![Tab::new('a'), Tab::new('b')], 9).unwrap();
        assert_eq!(focused(&tabs), 'b');
        assert!(Tabs::<char>::restore(Vec::new(), 0).is_none());
    }

    fn focused(tabs: &Tabs<char>) -> char {
        *tabs.active().focused().unwrap()
    }

    #[test]
    fn new_tab_opens_next_to_the_active_one() {
        let mut tabs = Tabs::new('a');
        tabs.open('b');
        tabs.select(0);
        tabs.open('c');

        let order: Vec<_> = tabs.all().iter().map(|t| *t.focused().unwrap()).collect();
        assert_eq!(order, ['a', 'c', 'b']);
        assert_eq!(focused(&tabs), 'c');
    }

    #[test]
    fn switching_tabs_wraps_around() {
        let mut tabs = Tabs::new('a');
        tabs.open('b');
        tabs.select_next();
        assert_eq!(focused(&tabs), 'a');
        tabs.select_previous();
        assert_eq!(focused(&tabs), 'b');
    }

    #[test]
    fn closing_an_earlier_tab_keeps_the_active_one() {
        let mut tabs = Tabs::new('a');
        tabs.open('b');
        tabs.open('c');
        tabs.select(1);
        tabs.close_tab(0);
        assert_eq!(focused(&tabs), 'b');
    }

    #[test]
    fn splitting_focuses_the_new_pane_and_closing_returns() {
        let mut tabs = Tabs::new('a');
        tabs.split(Axis::Vertical, 'b');
        assert_eq!(focused(&tabs), 'b');

        tabs.focus_adjacent(Direction::Left);
        assert_eq!(focused(&tabs), 'a');

        assert_eq!(tabs.close_focused(), Closed::Pane);
        assert_eq!(focused(&tabs), 'b');
        assert_eq!(tabs.close_focused(), Closed::Last);
    }

    #[test]
    fn moving_a_tab_keeps_it_active() {
        let mut tabs = Tabs::new('a');
        tabs.open('b');
        tabs.open('c');
        tabs.move_active(0);
        let order: Vec<_> = tabs.all().iter().map(|t| *t.focused().unwrap()).collect();
        assert_eq!(order, ['c', 'a', 'b']);
        assert_eq!(focused(&tabs), 'c');

        tabs.move_active(3);
        assert_eq!(tabs.active_index(), 0);
    }

    #[test]
    fn an_empty_name_restores_the_automatic_title() {
        let mut tabs = Tabs::new('a');
        tabs.active_mut().rename(" api ");
        assert_eq!(tabs.active().name(), Some("api"));
        tabs.active_mut().rename("  ");
        assert_eq!(tabs.active().name(), None);
    }

    #[test]
    fn a_maximized_pane_follows_the_focus_until_it_is_alone() {
        let mut tabs = Tabs::new('a');
        tabs.active_mut().toggle_maximize();
        assert!(!tabs.active().is_maximized());

        tabs.split(Axis::Vertical, 'b');
        tabs.active_mut().toggle_maximize();
        tabs.focus_adjacent(Direction::Left);
        assert_eq!(focused(&tabs), 'a');
        assert_eq!(
            tabs.active().panes().maximized(),
            Some(tabs.active().focus())
        );

        tabs.close_where(|content| *content == 'b');
        assert!(!tabs.active().is_maximized());
    }

    #[test]
    fn a_shell_that_ends_in_the_background_closes_only_its_pane() {
        let mut tabs = Tabs::new('a');
        tabs.split(Axis::Vertical, 'b');
        tabs.open('c');

        assert_eq!(tabs.close_where(|content| *content == 'a'), Closed::Pane);
        assert_eq!(focused(&tabs), 'c');
        assert_eq!(tabs.close_where(|content| *content == 'b'), Closed::Pane);
        assert_eq!(tabs.all().len(), 1);
        assert_eq!(focused(&tabs), 'c');
    }
}
