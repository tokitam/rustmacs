//! Windows and their layout: a binary tree of splits that fills the frame
//! above the echo area.

/// An area of the screen, in cells.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Rect {
    pub fn contains(&self, x: usize, y: usize) -> bool {
        (self.x..self.x + self.width).contains(&x) && (self.y..self.y + self.height).contains(&y)
    }
}

/// A window shows a buffer with its own scroll position. The last row of
/// its area is its mode line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Window {
    /// Index of the buffer shown.
    pub(crate) buffer: usize,
    /// Point of this window while it is not selected. The selected window's
    /// point is the buffer's point.
    pub(crate) point: usize,
    /// First logical line shown.
    pub top_line: usize,
    /// First screen row of `top_line` shown (for wrapped lines).
    pub top_row: usize,
    /// Horizontal scroll in columns (truncate mode only).
    pub hscroll: usize,
    /// Created to display a buffer (`list-buffers`); `q` deletes it again.
    pub(crate) temporary: bool,
}

impl Window {
    pub(crate) fn showing(buffer: usize, point: usize) -> Self {
        Self {
            buffer,
            point,
            ..Self::default()
        }
    }
}

/// Smallest window height (including the mode line) and width a split may create.
pub(crate) const MIN_HEIGHT: usize = 4;
pub(crate) const MIN_WIDTH: usize = 10;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Split {
    /// One window above the other (`C-x 2`).
    Below,
    /// Side by side, with a one-column divider (`C-x 3`).
    Right,
}

/// The window tree. Leaves hold indices into the editor's window list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Node {
    Leaf(usize),
    Split {
        dir: Split,
        first: Box<Node>,
        second: Box<Node>,
    },
}

impl Node {
    /// Window indices in cyclic order (top-left first).
    pub fn leaves(&self) -> Vec<usize> {
        let mut out = Vec::new();
        self.collect(&mut out);
        out
    }

    fn collect(&self, out: &mut Vec<usize>) {
        match self {
            Self::Leaf(id) => out.push(*id),
            Self::Split { first, second, .. } => {
                first.collect(out);
                second.collect(out);
            }
        }
    }

    /// Splits leaf `id`: it keeps the first half and `new` gets the second.
    pub fn split(&mut self, id: usize, new: usize, dir: Split) -> bool {
        match self {
            Self::Leaf(l) if *l == id => {
                *self = Self::Split {
                    dir,
                    first: Box::new(Self::Leaf(id)),
                    second: Box::new(Self::Leaf(new)),
                };
                true
            }
            Self::Leaf(_) => false,
            Self::Split { first, second, .. } => {
                first.split(id, new, dir) || second.split(id, new, dir)
            }
        }
    }

    /// Removes leaf `id`; its sibling takes over the space. Returns false if
    /// `id` is not found or is the only window.
    pub fn remove(&mut self, id: usize) -> bool {
        let Self::Split { first, second, .. } = self else {
            return false;
        };
        let keep = if **first == Self::Leaf(id) {
            Some(std::mem::replace(&mut **second, Self::Leaf(0)))
        } else if **second == Self::Leaf(id) {
            Some(std::mem::replace(&mut **first, Self::Leaf(0)))
        } else {
            None
        };
        match keep {
            Some(node) => {
                *self = node;
                true
            }
            None => first.remove(id) || second.remove(id),
        }
    }

    /// Renumbers leaves after window `removed` was taken out of the list.
    pub fn renumber(&mut self, removed: usize) {
        match self {
            Self::Leaf(id) => {
                if *id > removed {
                    *id -= 1;
                }
            }
            Self::Split { first, second, .. } => {
                first.renumber(removed);
                second.renumber(removed);
            }
        }
    }

    /// Assigns an area to each window, in cyclic order, and collects the
    /// one-column dividers between side-by-side windows.
    pub fn layout(&self, area: Rect, windows: &mut Vec<(usize, Rect)>, dividers: &mut Vec<Rect>) {
        match self {
            Self::Leaf(id) => windows.push((*id, area)),
            Self::Split { dir, first, second } => {
                let (a, b) = match dir {
                    Split::Below => {
                        let h1 = area.height.div_ceil(2);
                        (
                            Rect { height: h1, ..area },
                            Rect {
                                y: area.y + h1,
                                height: area.height - h1,
                                ..area
                            },
                        )
                    }
                    Split::Right => {
                        let w1 = area.width.saturating_sub(1).div_ceil(2);
                        let divider = Rect {
                            x: area.x + w1,
                            width: area.width.min(1),
                            ..area
                        };
                        dividers.push(divider);
                        (
                            Rect { width: w1, ..area },
                            Rect {
                                x: divider.x + divider.width,
                                width: area.width.saturating_sub(w1 + 1),
                                ..area
                            },
                        )
                    }
                };
                first.layout(a, windows, dividers);
                second.layout(b, windows, dividers);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(node: &Node, w: usize, h: usize) -> (Vec<(usize, Rect)>, Vec<Rect>) {
        let (mut windows, mut dividers) = (Vec::new(), Vec::new());
        let area = Rect {
            x: 0,
            y: 0,
            width: w,
            height: h,
        };
        node.layout(area, &mut windows, &mut dividers);
        (windows, dividers)
    }

    #[test]
    fn split_and_layout() {
        let mut tree = Node::Leaf(0);
        assert!(tree.split(0, 1, Split::Below));
        assert!(tree.split(1, 2, Split::Right));
        assert_eq!(tree.leaves(), vec![0, 1, 2]);
        let (windows, dividers) = layout(&tree, 80, 23);
        let rect = |x, y, width, height| Rect {
            x,
            y,
            width,
            height,
        };
        assert_eq!(windows[0], (0, rect(0, 0, 80, 12)));
        assert_eq!(windows[1], (1, rect(0, 12, 40, 11)));
        assert_eq!(windows[2], (2, rect(41, 12, 39, 11)));
        assert_eq!(dividers, vec![rect(40, 12, 1, 11)]);
    }

    #[test]
    fn remove_gives_space_to_sibling() {
        let mut tree = Node::Leaf(0);
        tree.split(0, 1, Split::Below);
        tree.split(0, 2, Split::Right);
        assert!(tree.remove(2));
        assert_eq!(
            tree,
            Node::Split {
                dir: Split::Below,
                first: Box::new(Node::Leaf(0)),
                second: Box::new(Node::Leaf(1)),
            }
        );
        assert!(tree.remove(0));
        assert_eq!(tree, Node::Leaf(1));
        assert!(!tree.remove(1));
        tree.renumber(0);
        assert_eq!(tree, Node::Leaf(0));
    }
}
