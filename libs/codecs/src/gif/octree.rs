//! Octree colour quantiser. Two passes: every pixel is added to the tree, the tree is reduced to the requested number of
//! leaves, then each non-transparent pixel looks up its leaf. Quirk kept: fully transparent pixels are added to the tree too
//! (their RGB takes part in the palette).
//!
//! Original: `SkiaOctreeQuantizer`, after Morgan Skinner's MSDN sample. Ported from:
//! `$TS packages/core/src/formats/image/gif/octree-quantizer.ts`.
// Tree depth is at most 8 and node ids index an arena that only grows by `push`; channel sums are u64 (255 times the pixel
// count at most), so plain arithmetic and indexing stay in range.
#![allow(clippy::arithmetic_side_effects, clippy::indexing_slicing)]

use super::indexed::{GifColor, IndexedImage};
use crate::error::CodecError;
use sx_raster::RgbaImage;

// Bit masks for the 8 levels of the tree, most significant bit first
const MASK: [u32; 8] = [0x80, 0x40, 0x20, 0x10, 0x08, 0x04, 0x02, 0x01];

/// One node of the tree, stored in the arena of its [`Octree`].
struct Node {
    leaf: bool,
    pixel_count: u64,
    red: u64,
    green: u64,
    blue: u64,
    children: [Option<usize>; 8],
    next_reducible: Option<usize>,
    palette_index: usize,
}

/// The child slot of a colour at `level`. C# masks shift counts to 5 bits, so a negative count wraps like it does there.
fn child_index(r: u8, g: u8, b: u8, level: usize) -> usize {
    let shift = 7i32 - level as i32;
    let mask = MASK.get(level).copied().unwrap_or(0);
    // Shift by (n & 31), exactly as the 32-bit C# operator does
    let by = |value: u8, offset: i32| (u32::from(value) & mask) >> (((shift - offset) & 31) as u32);
    (by(r, 2) | by(g, 1) | by(b, 0)) as usize
}

struct Octree {
    nodes: Vec<Node>,
    leaves: usize,
    reducible_nodes: [Option<usize>; 9],
    previous_node: Option<usize>,
    previous_color: u32,
    max_color_bits: usize,
}

impl Octree {
    fn new(max_color_bits: usize) -> Self {
        let mut tree = Self {
            nodes: Vec::new(),
            leaves: 0,
            reducible_nodes: [None; 9],
            previous_node: None,
            previous_color: 0,
            max_color_bits,
        };
        tree.new_node(0);
        tree
    }

    /// A new node at `level`: a leaf counts toward the palette, any other node waits in the reducible list of its level.
    fn new_node(&mut self, level: usize) -> usize {
        let leaf = level == self.max_color_bits;
        let id = self.nodes.len();
        let mut next_reducible = None;
        // A leaf counts toward the palette; any other node is chained into its level's reducible list
        if leaf {
            self.leaves += 1;
        } else {
            next_reducible = self.reducible_nodes[level];
            self.reducible_nodes[level] = Some(id);
        }
        self.nodes.push(Node {
            leaf,
            pixel_count: 0,
            red: 0,
            green: 0,
            blue: 0,
            children: [None; 8],
            next_reducible,
            palette_index: 0,
        });
        id
    }

    fn increment(&mut self, id: usize, r: u8, g: u8, b: u8) {
        // Add one pixel and its channels to the node's running sums
        let node = &mut self.nodes[id];
        node.pixel_count += 1;
        node.red += u64::from(r);
        node.green += u64::from(g);
        node.blue += u64::from(b);
    }

    fn add_color(&mut self, r: u8, g: u8, b: u8, a: u8) {
        // The C# ARGB int (B in the low byte); consecutive equal pixels skip the tree walk
        let argb = u32::from(b) | (u32::from(g) << 8) | (u32::from(r) << 16) | (u32::from(a) << 24);
        // Same colour as the previous pixel and its leaf is known: just count it
        if let (true, Some(previous)) = (self.previous_color == argb, self.previous_node) {
            self.increment(previous, r, g, b);
            return;
        }
        self.previous_color = argb;
        let mut id = 0usize;
        let mut level = 0usize;
        // Descend, creating children as needed, until the leaf
        while !self.nodes[id].leaf {
            let slot = child_index(r, g, b, level);
            // First colour through this branch creates the child
            id = match self.nodes[id].children[slot] {
                Some(child) => child,
                None => {
                    let child = self.new_node(level + 1);
                    self.nodes[id].children[slot] = Some(child);
                    child
                }
            };
            level += 1;
        }
        // A leaf only accumulates the colour and becomes the "previous" node for the run shortcut
        self.increment(id, r, g, b);
        self.previous_node = Some(id);
    }

    /// Merges the children of `id` into it and turns it into a leaf; returns how many leaves that removed.
    fn reduce_node(&mut self, id: usize) -> usize {
        let children = self.nodes[id].children;
        let (mut red, mut green, mut blue, mut count, mut merged) =
            (0u64, 0u64, 0u64, self.nodes[id].pixel_count, 0usize);
        // Sum every existing child and drop it
        for child in children.iter().flatten() {
            let node = &self.nodes[*child];
            red += node.red;
            green += node.green;
            blue += node.blue;
            count += node.pixel_count;
            merged += 1;
        }
        let node = &mut self.nodes[id];
        (node.red, node.green, node.blue, node.pixel_count) = (red, green, blue, count);
        node.children = [None; 8];
        node.leaf = true;
        // N children became one leaf
        merged.saturating_sub(1)
    }

    /// Merges the most recently added reducible node of the deepest level that has one.
    fn reduce(&mut self) -> Result<(), CodecError> {
        let mut index = self.max_color_bits - 1;
        // Find the deepest level that still has a reducible node
        while index > 0 && self.reducible_nodes[index].is_none() {
            index -= 1;
        }
        // Nothing left to merge (cannot happen while leaves exceed the target)
        let Some(id) = self.reducible_nodes[index] else {
            return Err(CodecError::invalid("octree", "no reducible node"));
        };
        self.reducible_nodes[index] = self.nodes[id].next_reducible;
        let removed = self.reduce_node(id);
        self.leaves = self.leaves.saturating_sub(removed);
        // The merged node may have been the one cached as "previous"
        self.previous_node = None;
        Ok(())
    }

    fn construct_palette(&mut self, id: usize, palette: &mut Vec<GifColor>) {
        // A leaf takes the next palette index and contributes its mean colour (integer division, like C#)
        if self.nodes[id].leaf {
            let node = &mut self.nodes[id];
            node.palette_index = palette.len();
            let count = node.pixel_count.max(1);
            palette.push(GifColor {
                r: (node.red / count) as u8,
                g: (node.green / count) as u8,
                b: (node.blue / count) as u8,
                a: 255,
            });
            // Done with this branch
            return;
        }
        let children = self.nodes[id].children;
        // Inner node: leaves in child order 0..7
        for child in children.iter().flatten() {
            self.construct_palette(*child, palette);
        }
    }

    fn palettize(&mut self, color_count: usize) -> Result<Vec<GifColor>, CodecError> {
        // Merge until the leaf count fits
        while self.leaves > color_count {
            self.reduce()?;
        }
        let mut palette = Vec::new();
        self.construct_palette(0, &mut palette);
        Ok(palette)
    }

    fn get_palette_index(&self, r: u8, g: u8, b: u8) -> Result<usize, CodecError> {
        let mut id = 0usize;
        let mut level = 0usize;
        // Descend to the leaf of this colour
        while !self.nodes[id].leaf {
            // Every pixel was added in the first pass, so its path exists
            id = self.nodes[id].children[child_index(r, g, b, level)]
                .ok_or_else(|| CodecError::invalid("octree", "path missing for a colour that was added"))?;
            level += 1;
        }
        Ok(self.nodes[id].palette_index)
    }
}

/// Original: `new SkiaOctreeQuantizer(maxColors, maxColorBits).Quantize(bitmap)`. `max_colors` is 255 or 15 (`GIFQuality`); the
/// palette always has 256 entries: the tree colours first, black padding, and the transparent entry at index `max_colors`.
pub fn quantize_octree(
    image: &RgbaImage,
    max_colors: usize,
    max_color_bits: usize,
) -> Result<IndexedImage, CodecError> {
    // The original rejects these before building the tree
    if max_colors > 255 {
        return Err(CodecError::out_of_range("octree", "colour count (255 at most)"));
    }
    // Zero colours or bits outside 1..=8 cannot build a tree
    if !(1..=8).contains(&max_color_bits) || max_colors == 0 {
        // Typed error
        return Err(CodecError::out_of_range(
            "octree",
            "colour bits (1 to 8) or count (1 or more)",
        ));
    }
    let mut octree = Octree::new(max_color_bits);
    // 1. First pass: every pixel, transparent ones included, goes into the tree
    for p in image.data().chunks_exact(4) {
        octree.add_color(p[0], p[1], p[2], p[3]);
    }
    // 2. Reduce to max_colors - 1 leaves; the freed slot is the transparent colour
    let mut palette = vec![
        GifColor {
            r: 0,
            g: 0,
            b: 0,
            a: 255
        };
        256
    ];
    // Copy the tree colours over the padding
    for (slot, color) in palette.iter_mut().zip(octree.palettize(max_colors - 1)?) {
        *slot = color;
    }
    palette[max_colors] = GifColor {
        r: 0,
        g: 0,
        b: 0,
        a: 0,
    };
    // 3. Second pass: transparent pixels (alpha 0) use the transparent entry, others their leaf
    let mut indices = Vec::with_capacity(image.data().len() / 4);
    // Look up the leaf of every pixel
    for p in image.data().chunks_exact(4) {
        // Alpha above 0 counts as opaque here (only exactly 0 is transparent, unlike the adaptive quantiser's 128)
        if p[3] > 0 {
            indices.push(octree.get_palette_index(p[0], p[1], p[2])? as u8);
        } else {
            indices.push(max_colors as u8);
        }
    }
    IndexedImage::new(image.width(), image.height(), indices, palette)
}
