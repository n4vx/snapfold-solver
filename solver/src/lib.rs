//! Snapfold's postflop solver: one spot in, one solved decision out.
//!
//! The contract is `src/lib/solverTypes.ts` in the app. This crate reads a
//! `SolverInput` as JSON, builds the full tree with b-inary's postflop-solver
//! (exact Discounted CFR, no card or bet abstraction beyond the sizes asked
//! for), solves it to the target exploitability, then replays the hand's
//! `line` through the solved tree to the decision being reviewed and returns
//! that node as a `SolverResult` (minus `ms`, which the worker adds).
//!
//! Where the tree starts. With no `turn` in the input it starts at the flop,
//! as it always has. With `turn` (and optionally `river`) it starts at that
//! street, with those cards already dealt: a pot that was multiway on the flop
//! and heads-up by the turn. The pot, stacks and `line` are then those of the
//! later street; the spot builder (solveSpot.ts) supplies them.
//!
//! Units. The app speaks big blinds as floats; the engine wants integers. Every
//! amount is multiplied by `SCALE` (100, so 0.01bb is the smallest chip) on the
//! way in and divided on the way out. `target_exploitability` in the engine is
//! in CHIPS, not a share of the pot (postflop-solver issue #44): the input's
//! share is multiplied by the scaled starting pot here.
//!
//! EV convention. postflop-solver's `expected_values_detail` returns, per hand
//! and action, the chips the player expects to collect from the pot at the end
//! of the hand MINUS the chips he will still put in from this node on. Folding
//! is 0 by construction; checking down a pot of P with the nuts is P. That is
//! exactly the app's "measured from the start of the decision, chips already in
//! the pot count as won", so the conversion is only the division by `SCALE`.
//! (Derivation: internal payoffs are `received - committed - pot/2`; the
//! accessor adds back `pot/2 + node.amount + max(0, own - their street bet)`,
//! i.e. everything this player has committed so far. The toy-game test in
//! test/solver.test.mjs pins it: the nuts checking back a 10bb river is +10.)
//!
//! Errors are human sentences: they are shown to him as the reason a solve did
//! not happen.

use postflop_solver::*;
use serde::{Deserialize, Serialize};

pub const SCALE: f64 = 100.0;

// ---------------------------------------------------------------- input ----

#[derive(Deserialize, Clone)]
pub struct StreetSizes {
    pub bet: String,
    pub raise: String,
}

#[derive(Deserialize, Clone)]
pub struct PlayerSizes {
    pub flop: StreetSizes,
    pub turn: StreetSizes,
    pub river: StreetSizes,
}

#[derive(Deserialize, Clone)]
pub struct DonkSizes {
    pub turn: String,
    pub river: String,
}

#[derive(Deserialize, Clone)]
pub struct TreeSizes {
    pub oop: PlayerSizes,
    pub ip: PlayerSizes,
    pub donk: Option<DonkSizes>,
}

#[derive(Deserialize, Clone)]
pub struct LineStep {
    pub kind: String,
    pub player: Option<String>,
    pub action: Option<String>,
    pub to: Option<f64>,
    pub card: Option<String>,
}

#[derive(Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct SolverInput {
    pub oop_range: String,
    pub ip_range: String,
    pub flop: [String; 3],
    /// Set when the tree starts at the turn (or river): cards already dealt.
    pub turn: Option<String>,
    pub river: Option<String>,
    pub starting_pot: f64,
    pub effective_stack: f64,
    pub sizes: TreeSizes,
    pub all_in_threshold: Option<f64>,
    pub line: Vec<LineStep>,
    pub target_exploitability: Option<f64>,
    pub max_iterations: Option<u32>,
}

// --------------------------------------------------------------- output ----

#[derive(Serialize)]
pub struct NodeAction {
    pub kind: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub to: Option<f64>,
    pub label: String,
}

#[derive(Serialize)]
pub struct NodeOut {
    pub player: &'static str,
    pub actions: Vec<NodeAction>,
    pub strategy: serde_json::Map<String, serde_json::Value>,
    pub ev: serde_json::Map<String, serde_json::Value>,
    pub weights: serde_json::Map<String, serde_json::Value>,
    pub overall: Vec<f64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultOut {
    pub node: NodeOut,
    pub approximations: Vec<String>,
    /// bb, like every other amount
    pub exploitability: f64,
    pub iterations: u32,
    #[serde(rename = "memoryMB")]
    pub memory_mb: f64,
}

// ---------------------------------------------------------------- solve ----

pub struct Solve {
    game: PostFlopGame,
    input: SolverInput,
    target: f32,
    max_iterations: u32,
    iteration: u32,
    exploitability: f32,
    started: bool,
    finalized: bool,
    compressed: bool,
}

fn chips(bb: f64) -> i32 {
    (bb * SCALE).round() as i32
}

fn bb(chips: i32) -> f64 {
    chips as f64 / SCALE
}

/// "2.4", "7", "18.5" — at most two decimals, no trailing zeros.
pub fn fmt_bb(x: f64) -> String {
    let s = format!("{:.2}", x);
    let s = s.trim_end_matches('0').trim_end_matches('.');
    s.to_string()
}

fn sizes(s: &StreetSizes, who: &str, street: &str) -> Result<BetSizeOptions, String> {
    BetSizeOptions::try_from((s.bet.as_str(), s.raise.as_str())).map_err(|e| {
        format!(
            "The {who} {street} sizes \"{}\" / \"{}\" are not valid solver sizes: {e}",
            s.bet, s.raise
        )
    })
}

fn donk(s: &str, street: &str) -> Result<DonkSizeOptions, String> {
    DonkSizeOptions::try_from(s)
        .map_err(|e| format!("The {street} donk sizes \"{s}\" are not valid solver sizes: {e}"))
}

fn card(s: &str) -> Result<Card, String> {
    card_from_str(s).map_err(|_| format!("\"{s}\" is not a card."))
}

impl Solve {
    /// Parses the input and builds the tree. Nothing big is allocated yet:
    /// `memory_usage` can be read and the solve refused before it is.
    pub fn new(json: &str) -> Result<Solve, String> {
        let input: SolverInput =
            serde_json::from_str(json).map_err(|e| format!("The solver was handed a malformed spot: {e}"))?;

        let oop: Range = input
            .oop_range
            .parse()
            .map_err(|e| format!("OOP's range could not be read: {e}"))?;
        let ip: Range = input
            .ip_range
            .parse()
            .map_err(|e| format!("IP's range could not be read: {e}"))?;
        let flop = [card(&input.flop[0])?, card(&input.flop[1])?, card(&input.flop[2])?];
        if flop[0] == flop[1] || flop[0] == flop[2] || flop[1] == flop[2] {
            return Err("The flop has the same card twice.".into());
        }
        let turn = match input.turn.as_deref() {
            Some(t) => {
                let c = card(t)?;
                if flop.contains(&c) {
                    return Err(format!("The turn card {t} is already on the flop."));
                }
                c
            }
            None => NOT_DEALT,
        };
        let river = match input.river.as_deref() {
            Some(r) => {
                if turn == NOT_DEALT {
                    return Err("A spot that starts at the river needs the turn card too.".into());
                }
                let c = card(r)?;
                if flop.contains(&c) || c == turn {
                    return Err(format!("The river card {r} is already on the board."));
                }
                c
            }
            None => NOT_DEALT,
        };
        let initial_state = if river != NOT_DEALT {
            BoardState::River
        } else if turn != NOT_DEALT {
            BoardState::Turn
        } else {
            BoardState::Flop
        };
        let start_street = STREETS[initial_state as usize].to_lowercase();

        let s = &input.sizes;
        // No `donk` means NO donk bets (agreed with solveSpot.ts, which sets it
        // only when the hand actually contains a lead). The engine's own
        // default for None would be "lead with your normal bet sizes".
        let (turn_donk, river_donk) = match &s.donk {
            Some(d) => (Some(donk(&d.turn, "turn")?), Some(donk(&d.river, "river")?)),
            None => (Some(donk("", "turn")?), Some(donk("", "river")?)),
        };
        let starting_pot = chips(input.starting_pot);
        let effective_stack = chips(input.effective_stack);
        if starting_pot <= 0 {
            return Err(format!("The pot at the start of the {start_street} must be more than zero."));
        }
        if effective_stack <= 0 {
            return Err(format!("There are no chips behind to play the {start_street} with."));
        }

        let tree_config = TreeConfig {
            initial_state,
            starting_pot,
            effective_stack,
            rake_rate: 0.0,
            rake_cap: 0.0,
            flop_bet_sizes: [sizes(&s.oop.flop, "OOP", "flop")?, sizes(&s.ip.flop, "IP", "flop")?],
            turn_bet_sizes: [sizes(&s.oop.turn, "OOP", "turn")?, sizes(&s.ip.turn, "IP", "turn")?],
            river_bet_sizes: [sizes(&s.oop.river, "OOP", "river")?, sizes(&s.ip.river, "IP", "river")?],
            turn_donk_sizes: turn_donk,
            river_donk_sizes: river_donk,
            add_allin_threshold: input.all_in_threshold.unwrap_or(1.5),
            force_allin_threshold: 0.15,
            // 0, not the engine's usual 0.1: merging drops a size within ~10% of
            // the pot of a bigger one (66% beside 75% goes), and the spot builder
            // injects his ACTUAL size on purpose so the line replays exactly.
            // solveSpot.ts already skips a size within 3% of a default.
            merging_threshold: 0.0,
        };
        let card_config = CardConfig {
            range: [oop, ip],
            flop,
            turn,
            river,
        };
        let tree = ActionTree::new(tree_config).map_err(|e| format!("The bet tree could not be built: {e}"))?;
        let game = PostFlopGame::with_config(card_config, tree)
            .map_err(|e| format!("The spot could not be set up: {e}"))?;

        let target = (input.target_exploitability.unwrap_or(0.005) * starting_pot as f64) as f32;
        let max_iterations = input.max_iterations.unwrap_or(1000);
        Ok(Solve {
            game,
            input,
            target,
            max_iterations,
            iteration: 0,
            exploitability: f32::INFINITY,
            started: false,
            finalized: false,
            compressed: false,
        })
    }

    /// Bytes the solve will take: (32-bit floats, 16-bit compressed).
    pub fn memory_usage(&self) -> (u64, u64) {
        self.game.memory_usage()
    }

    /// Allocates within `budget` bytes, full precision if it fits, 16-bit if
    /// only that fits, and refuses — before allocating anything — otherwise.
    /// Returns whether compression was used.
    pub fn allocate(&mut self, budget: f64) -> Result<bool, String> {
        let (full, compressed) = self.game.memory_usage();
        let compress = if (full as f64) <= budget {
            false
        } else if (compressed as f64) <= budget {
            true
        } else {
            return Err(format!(
                "This spot is too big to solve on this device: it needs about {} of memory and this device can give the solver about {}. Fewer bet sizes in the tree make it smaller.",
                human_bytes(compressed as f64),
                human_bytes(budget)
            ));
        };
        self.game.allocate_memory(compress);
        self.compressed = compress;
        // Walk the line now, before any iteration: a line the tree cannot follow
        // fails in milliseconds instead of after the whole solve.
        let checked = reach_decision(&mut self.game, &self.input.line).map(|_| ());
        self.game.back_to_root();
        checked?;
        Ok(compress)
    }

    /// Runs up to `n` more iterations, stopping early at the target. Returns
    /// true when the solve is finished (target reached or iterations spent).
    pub fn run(&mut self, n: u32) -> bool {
        if !self.started {
            self.started = true;
            self.exploitability = compute_exploitability(&self.game);
        }
        let mut ran = 0;
        while ran < n && !self.done() {
            solve_step(&self.game, self.iteration);
            self.iteration += 1;
            ran += 1;
        }
        if ran > 0 {
            self.exploitability = compute_exploitability(&self.game);
        }
        self.done()
    }

    pub fn done(&self) -> bool {
        self.started && (self.exploitability <= self.target || self.iteration >= self.max_iterations)
    }

    pub fn iterations(&self) -> u32 {
        self.iteration
    }

    pub fn exploitability_bb(&self) -> f64 {
        self.exploitability as f64 / SCALE
    }

    pub fn target_bb(&self) -> f64 {
        self.target as f64 / SCALE
    }

    pub fn compressed(&self) -> bool {
        self.compressed
    }

    /// Finalizes, replays `line`, and reads the decision node.
    pub fn result(&mut self) -> Result<ResultOut, String> {
        if !self.finalized {
            finalize(&mut self.game);
            self.finalized = true;
        }
        let game = &mut self.game;
        game.back_to_root();
        let approximations = reach_decision(game, &self.input.line)?;
        game.cache_normalized_weights();
        let player = game.current_player();
        let actions = game.available_actions();
        let num_actions = actions.len();
        let hands = game.private_cards(player).to_vec();
        let num_hands = hands.len();
        let strategy = game.strategy();
        let ev = game.expected_values_detail(player);
        let weights = game.weights(player).to_vec();
        let normalized = game.normalized_weights(player).to_vec();
        let board_mask: u64 = game.current_board().iter().fold(0, |m, &c| m | (1u64 << c));

        let mut strat_out = serde_json::Map::new();
        let mut ev_out = serde_json::Map::new();
        let mut w_out = serde_json::Map::new();
        let mut overall = vec![0.0f64; num_actions];
        let mut total_weight = 0.0f64;
        for (h, &(lo, hi)) in hands.iter().enumerate() {
            if board_mask & ((1u64 << lo) | (1u64 << hi)) != 0 {
                continue;
            }
            let key = combo_key(lo, hi);
            let w = weights[h] as f64;
            let freqs: Vec<f64> = (0..num_actions).map(|a| strategy[a * num_hands + h] as f64).collect();
            for (a, f) in freqs.iter().enumerate() {
                overall[a] += w * f;
            }
            total_weight += w;
            strat_out.insert(key.clone(), round_vec(&freqs, 4));
            w_out.insert(key.clone(), serde_json::json!(round(w, 4)));
            // A combo that cannot be here (zero reach) has no meaningful EV;
            // the engine writes 0 for it. Left out rather than shown as 0.
            if normalized[h] > 0.0 {
                let evs: Vec<f64> = (0..num_actions).map(|a| ev[a * num_hands + h] as f64 / SCALE).collect();
                ev_out.insert(key, round_vec(&evs, 3));
            }
        }
        if total_weight > 0.0 {
            for o in overall.iter_mut() {
                *o = round(*o / total_weight, 4);
            }
        }

        let (full, compressed) = game.memory_usage();
        let bytes = if self.compressed { compressed } else { full };
        Ok(ResultOut {
            node: NodeOut {
                player: if player == 0 { "oop" } else { "ip" },
                actions: actions.iter().map(node_action).collect(),
                strategy: strat_out,
                ev: ev_out,
                weights: w_out,
                overall,
            },
            approximations,
            exploitability: round(self.exploitability as f64 / SCALE, 4),
            iterations: self.iteration,
            memory_mb: round(bytes as f64 / (1024.0 * 1024.0), 1),
        })
    }

    pub fn result_json(&mut self) -> Result<String, String> {
        let r = self.result()?;
        serde_json::to_string(&r).map_err(|e| e.to_string())
    }
}

fn round(x: f64, digits: i32) -> f64 {
    let p = 10f64.powi(digits);
    (x * p).round() / p
}

fn round_vec(v: &[f64], digits: i32) -> serde_json::Value {
    serde_json::Value::Array(v.iter().map(|&x| serde_json::json!(round(x, digits))).collect())
}

fn human_bytes(b: f64) -> String {
    let gb = b / (1024.0 * 1024.0 * 1024.0);
    if gb >= 1.0 {
        format!("{:.1} GB", gb)
    } else {
        format!("{:.0} MB", b / (1024.0 * 1024.0))
    }
}

/// "AhKd": higher rank first; on a pair the higher suit (c<d<h<s) first.
/// Card ids are 4*rank+suit, so "higher id first" is exactly that order.
pub fn combo_key(a: Card, b: Card) -> String {
    let (hi, lo) = if a > b { (a, b) } else { (b, a) };
    format!("{}{}", card_to_string(hi).unwrap(), card_to_string(lo).unwrap())
}

fn node_action(a: &Action) -> NodeAction {
    match *a {
        Action::Fold => NodeAction { kind: "fold", to: None, label: "Fold".into() },
        Action::Check => NodeAction { kind: "check", to: None, label: "Check".into() },
        Action::Call => NodeAction { kind: "call", to: None, label: "Call".into() },
        Action::Bet(x) => NodeAction { kind: "bet", to: Some(bb(x)), label: format!("Bet {}", fmt_bb(bb(x))) },
        Action::Raise(x) => {
            NodeAction { kind: "raise", to: Some(bb(x)), label: format!("Raise to {}", fmt_bb(bb(x))) }
        }
        Action::AllIn(x) => {
            NodeAction { kind: "allin", to: Some(bb(x)), label: format!("All-in {}", fmt_bb(bb(x))) }
        }
        _ => NodeAction { kind: "check", to: None, label: "?".into() },
    }
}

fn aggressive_amount(a: &Action) -> Option<i32> {
    match *a {
        Action::Bet(x) | Action::Raise(x) | Action::AllIn(x) => Some(x),
        _ => None,
    }
}

const STREETS: [&str; 3] = ["Flop", "Turn", "River"];

/// `replay`, then insist the line ends where a player has a decision.
fn reach_decision(game: &mut PostFlopGame, line: &[LineStep]) -> Result<Vec<String>, String> {
    let notes = replay(game, line)?;
    if game.is_terminal_node() {
        return Err("The hand is already over at the end of this line; there is no decision to solve.".into());
    }
    if game.is_chance_node() {
        return Err("The line stops before the next card is dealt; there is no decision to solve yet.".into());
    }
    Ok(notes)
}

/// Walks `line` from the root — the flop, or the turn/river when the spot
/// starts there. Returns the notes for every bet that had to be mapped to a
/// different size; errors when the line cannot be followed.
pub fn replay(game: &mut PostFlopGame, line: &[LineStep]) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    // The root's street: 3 board cards = flop (0), 4 = turn (1), 5 = river (2).
    let mut street = game.current_board().len().saturating_sub(3).min(2);
    for (i, step) in line.iter().enumerate() {
        let n = i + 1;
        if game.is_terminal_node() {
            return Err(format!("Step {n} of the line comes after the hand has already ended in the solver tree."));
        }
        if step.kind == "deal" {
            let c = card(step.card.as_deref().unwrap_or(""))?;
            if !game.is_chance_node() {
                return Err(format!(
                    "Step {n} deals {} but the betting on the {} is not finished in the solver tree.",
                    step.card.as_deref().unwrap_or("?"),
                    STREETS[street].to_lowercase()
                ));
            }
            if game.possible_cards() & (1u64 << c) == 0 {
                return Err(format!("{} cannot be dealt: it is already on the board.", step.card.as_deref().unwrap_or("?")));
            }
            game.play(c as usize);
            street = (street + 1).min(2);
            continue;
        }
        if step.kind != "action" {
            return Err(format!("Step {n} of the line is neither an action nor a card."));
        }
        if game.is_chance_node() {
            return Err(format!("Step {n} is an action but the solver expects the next card to be dealt first."));
        }
        let who = step.player.as_deref().unwrap_or("");
        let expected = if game.current_player() == 0 { "oop" } else { "ip" };
        if who != expected {
            return Err(format!(
                "Step {n}: the line has {} acting, but it is {}'s turn in the solver tree.",
                who.to_uppercase(),
                expected.to_uppercase()
            ));
        }
        let actions = game.available_actions();
        let act = step.action.as_deref().unwrap_or("");
        let idx = match act {
            "check" | "call" | "fold" => {
                let want = match act {
                    "check" => Action::Check,
                    "call" => Action::Call,
                    _ => Action::Fold,
                };
                actions.iter().position(|a| *a == want).ok_or_else(|| {
                    format!("Step {n}: {} cannot {act} here in the solver tree.", who.to_uppercase())
                })?
            }
            "bet" | "raise" | "allin" => {
                let to = step.to.ok_or_else(|| format!("Step {n}: a {act} without an amount."))?;
                let target = chips(to);
                let candidates: Vec<(usize, i32)> = actions
                    .iter()
                    .enumerate()
                    .filter_map(|(i, a)| aggressive_amount(a).map(|x| (i, x)))
                    .collect();
                if candidates.is_empty() {
                    return Err(format!(
                        "Step {n}: {} {act}s to {}bb, but the solver tree has no bet or raise here.",
                        who.to_uppercase(),
                        fmt_bb(to)
                    ));
                }
                let allin = candidates.iter().find(|&&(i, _)| matches!(actions[i], Action::AllIn(_)));
                let (best, amount) = match (act, allin) {
                    ("allin", Some(&c)) => c,
                    _ => *candidates.iter().min_by_key(|&&(_, x)| (x - target).abs()).unwrap(),
                };
                let kind_changed = (act == "allin") != matches!(actions[best], Action::AllIn(_));
                if (amount - target).abs() > 1 || kind_changed {
                    let options: Vec<String> = candidates.iter().map(|&(i, _)| node_action(&actions[i]).label).collect();
                    let verb = match act {
                        "bet" => format!("bet {}", fmt_bb(to)),
                        "raise" => format!("raised to {}", fmt_bb(to)),
                        _ => format!("went all-in for {}", fmt_bb(to)),
                    };
                    notes.push(format!(
                        "{}: {} {verb}bb; the solver tree has {}, so this was solved as {}.",
                        STREETS[street],
                        who.to_uppercase(),
                        options.join(" / "),
                        node_action(&actions[best]).label
                    ));
                }
                best
            }
            _ => return Err(format!("Step {n}: unknown action \"{act}\".")),
        };
        game.play(idx);
    }
    Ok(notes)
}

// ----------------------------------------------------------------- wasm ----

#[cfg(target_arch = "wasm32")]
mod wasm {
    use super::*;
    use std::sync::Mutex;
    use wasm_bindgen::prelude::*;

    #[cfg(feature = "threads")]
    #[allow(unused_imports)]
    pub use wasm_bindgen_rayon::init_thread_pool; // exported to JS as initThreadPool

    static PANIC: Mutex<String> = Mutex::new(String::new());

    /// The engine signals impossible states with panics, which abort the wasm
    /// instance. The message is kept so the worker can say what happened.
    #[wasm_bindgen(start)]
    pub fn start() {
        std::panic::set_hook(Box::new(|info| {
            if let Ok(mut p) = PANIC.lock() {
                *p = info.to_string();
            }
        }));
    }

    #[wasm_bindgen]
    pub fn last_panic() -> String {
        PANIC.lock().map(|p| p.clone()).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn threaded() -> bool {
        cfg!(feature = "threads")
    }

    #[wasm_bindgen]
    pub struct WasmSolve(Solve);

    #[wasm_bindgen]
    impl WasmSolve {
        #[wasm_bindgen(constructor)]
        pub fn new(input_json: &str) -> Result<WasmSolve, JsError> {
            Solve::new(input_json).map(WasmSolve).map_err(|e| JsError::new(&e))
        }
        pub fn memory_bytes(&self, compressed: bool) -> f64 {
            let (f, c) = self.0.memory_usage();
            (if compressed { c } else { f }) as f64
        }
        pub fn allocate(&mut self, budget_bytes: f64) -> Result<bool, JsError> {
            self.0.allocate(budget_bytes).map_err(|e| JsError::new(&e))
        }
        pub fn run(&mut self, n: u32) -> bool {
            self.0.run(n)
        }
        pub fn iterations(&self) -> u32 {
            self.0.iterations()
        }
        pub fn exploitability_bb(&self) -> f64 {
            self.0.exploitability_bb()
        }
        pub fn target_bb(&self) -> f64 {
            self.0.target_bb()
        }
        pub fn result(&mut self) -> Result<String, JsError> {
            self.0.result_json().map_err(|e| JsError::new(&e))
        }
    }
}
