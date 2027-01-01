//! Short conceptual explanations teach the Rust idea behind each Academy
//! lesson. Existing objectives, training fixtures and grading remain intact.
pub fn explain(id:&str)->Option<&'static str>{
    Some(match id {
        "hello-farm"=>"A Rust program starts in main. println! is a macro: the exclamation mark means the compiler expands it before running the program. Its output appears in the console, not on the field.",
        "first-move"=>"Direction is an enum: a fixed set of valid values. Direction::East chooses one value without spelling directions as strings. Sensors let you verify the effect of the action.",
        "order-comments"=>"Rust executes statements in their written order. Comments explain intent and do not execute. When debugging a path, trace the coordinate after each movement statement.",
        "wrap-around"=>"The field is a torus: crossing an edge returns at the opposite edge. Coordinates are zero-based, so the largest valid coordinate is size minus one. The camera animation follows this seam.",
        "for-range"=>"0..n is a half-open range with exactly n values. The underscore discards an unused loop variable. Count iterations rather than writing the same action repeatedly.",
        "mutable-counter"=>"let creates an immutable binding by default. let mut allows it to be reassigned. A counter lets the program remember what it has done across iterations.",
        "inclusive-sum"=>"0..n excludes n, while 1..=n includes n. A running total is an accumulator: each iteration combines the old total with the new value.",
        "nested-tiles"=>"A nested loop runs the inner loop once for every outer iteration. Treat each inner pass as a row and each outer pass as a new row. This works beyond hard-coded 2×2 examples.",
        "while-wait"=>"A while loop repeats only while its condition is true. can_harvest() checks readiness; it does not harvest. Wait using farm sensors or actions so simulated time can advance.",
        "nested-harvest"=>"Two loops with independent bounds cover a square field systematically. Read the world size at runtime rather than assuming a fixed field size.",
        "if-harvest"=>"An if statement guards actions with a condition. Test readiness before changing a tile; the false path can deliberately do nothing. This prevents unnecessary or invalid work.",
        "if-else-ground"=>"if and else are mutually exclusive branches. Compare the Ground enum returned by a sensor, then perform the behavior appropriate for that kind of ground.",
        "and-logic"=>"&& requires both conditions and stops checking when the first is false. Combine cheap protective checks before expensive operations. It differs from ||, which needs only one true operand.",
        "else-if-appraiser"=>"An else-if chain checks conditions from top to bottom and takes only the first matching branch. Put more specific conditions before general ones.",
        "match-entity"=>"An Option contains Some(value) or None. match can recognize both and then distinguish individual Entity variants. Rust requires a pattern for every possible case.",
        "break-water"=>"break exits the nearest loop as soon as the relevant condition becomes true. Keeping the sensor close to the decision makes it easier to predict the final drone position.",
        "typed-arithmetic"=>"Rust will not silently convert between integer and floating-point variables. as f64 makes an explicit conversion so fractional arithmetic is possible; choose the type that matches the quantity.",
        "fn-greet"=>"A function names reusable behavior. An &str parameter borrows text without taking ownership. Each call can pass a different value while keeping the implementation in one place.",
        "fn-harvest-if-ready"=>"A function returning bool can report success to its caller. Put the guard and action together, then use the returned value to count successful work rather than attempted work.",
        "fn-silo-value"=>"A signature declares input types and the return type. The last expression without a semicolon becomes the returned value. Keep pure calculations separate from side effects.",
        "tuple-field-info"=>"A tuple groups a small fixed set of values of possibly different types. Destructuring with let (a, b) gives each component a clear name at the call site.",
        "triangular"=>"An accumulator starts at an identity value and updates for each element. Use the inclusive range to express the whole sum without manually expanding every term.",
        "array-ledger"=>"An array has a fixed length known at compile time. Its indices start at zero. Iterating through it is safer and more scalable than manually adding selected entries.",
        "vec-log"=>"Vec is a growable collection. Vec<u64> declares its element type; push adds a new element. The collection remembers results after each loop iteration.",
        "string-banner"=>"String owns growable text while &str borrows text. format! creates an owned String; push_str appends borrowed text. You can compose a message without repeated print calls.",
        "iterator-chain"=>"Iterators transform sequences lazily. filter keeps items, map transforms them, and sum or count consumes the iterator. The order of these operations changes the result.",
        "hashmap-entry"=>"A HashMap associates keys with values. entry(key).or_insert(0) obtains a mutable entry, creating it only when absent. This is a natural way to count crop types.",
        "hashset-unique"=>"A HashSet remembers distinct values without guaranteeing iteration order. Collect the values into a vector and sort it when repeatable output order matters.",
        "if-let-option"=>"if let is useful when you only want to handle one interesting match pattern. Some extracts the value; None simply skips that body without requiring a complete match expression.",
        "struct-plot"=>"A struct groups related fields into a named data type. impl defines behavior on it, and &self methods borrow the instance. This keeps plot calculations close to plot data.",
        "result-parse"=>"Result represents either Ok(value) or Err(error). Matching both outcomes makes invalid input an expected case instead of a panic. A useful function communicates failure explicitly.",
        "recursive-triangular"=>"Recursion reduces a problem into a smaller version of itself. It needs a base case that stops the calls. Verify both the stopping condition and the smaller recursive argument.",
        "closures-leaderboard"=>"A closure is an anonymous function that can capture its environment. sort_by uses a comparator to decide the ordering of two entries; apply a tie-breaker to make rankings deterministic.",
        "spawn-drones"=>"spawn_drone starts a separate worker on the same simulated farm. Its work can overlap other drone calls. join waits for the children so the final result includes all their work.",
        "capstone-tend-tile"=>"Combine a small reusable function, guarded actions, tuple return values and nested loops. Keep each tile's work independent so the same automation scales to larger fields.",
        _=>return None,
    })
}
#[cfg(test)]
mod tests{
    #[test] fn every_academy_lesson_has_an_explanation(){
        for e in crate::content::Content::load().exercises.iter().filter(|e|e.chapter.is_some()){
            assert!(super::explain(&e.id).is_some(),"{}",e.id);
        }
    }
}
