//! The dice themselves: how many there are, what each shows, and the total.  Nothing here knows
//! about a window.

/// The most dice the slider allows.
pub const MAX_DICE: usize = 4;

/// The dice on the table.
///
/// A die that was never rolled shows `0`, which the form draws as the one face and does not
/// count.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dice {
    /// How many dice are in play, `1` to [`MAX_DICE`].
    count: usize,
    /// What each die shows, `1` to `6`, or `0` for a die not rolled yet.
    faces: [u8; MAX_DICE],
    /// The state of the pseudo-random generator.
    seed: u64,
}

impl Dice {
    /// Creates the dice: three of them, none rolled.
    ///
    /// # Arguments
    ///
    /// * `seed` - Seeds the generator; the same seed rolls the same faces.
    ///
    /// # Returns
    ///
    /// The dice.
    pub fn new(seed: u64) -> Self {
        Self {
            count: 3,
            faces: [0; MAX_DICE],
            // A xorshift generator never leaves zero.
            seed: seed.max(1),
        }
    }

    /// Returns how many dice are in play.
    ///
    /// # Returns
    ///
    /// `1` to [`MAX_DICE`].
    pub fn count(&self) -> usize {
        self.count
    }

    /// Sets how many dice are in play.
    ///
    /// # Arguments
    ///
    /// * `count` - The number of dice; below one it becomes one, above [`MAX_DICE`] it becomes
    ///   [`MAX_DICE`].
    pub fn set_count(&mut self, count: usize) {
        self.count = count.clamp(1, MAX_DICE);
    }

    /// Returns what a die shows.
    ///
    /// # Arguments
    ///
    /// * `die` - The die's place, from zero.
    ///
    /// # Returns
    ///
    /// `1` to `6`, or `0` if the die is out of range or was not rolled.
    pub fn face(&self, die: usize) -> u8 {
        self.faces.get(die).copied().unwrap_or(0)
    }

    /// Returns the face to draw for a die: the one face for a die not rolled.
    ///
    /// # Arguments
    ///
    /// * `die` - The die's place, from zero.
    ///
    /// # Returns
    ///
    /// `1` to `6`.
    pub fn shown(&self, die: usize) -> u8 {
        self.face(die).max(1)
    }

    /// Rolls every die in play.
    pub fn roll(&mut self) {
        for die in 0..self.count {
            self.faces[die] = self.next_face();
        }
    }

    /// Returns the total of the dice in play.
    ///
    /// # Returns
    ///
    /// The sum of their faces; a die not rolled adds nothing.
    pub fn total(&self) -> u32 {
        self.faces[..self.count].iter().map(|&f| u32::from(f)).sum()
    }

    /// Returns the text of the label above the slider.
    ///
    /// # Returns
    ///
    /// `Dice: <count>`.
    pub fn count_text(&self) -> String {
        format!("Dice: {}", self.count)
    }

    /// Returns the text of the total label.
    ///
    /// # Returns
    ///
    /// `Total: <total>`.
    pub fn total_text(&self) -> String {
        format!("Total: {}", self.total())
    }

    /// Draws the next face from the generator.
    ///
    /// # Returns
    ///
    /// `1` to `6`.
    fn next_face(&mut self) -> u8 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;

        (self.seed % 6) as u8 + 1
    }
}
