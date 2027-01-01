// Native equivalents of the existing Academy and Trials evaluator checks.
// Content and thresholds are preserved from the original project.
use super::*;
pub fn check(id: &str, code: &str, stdout: &str, run: &RunOutput) -> Vec<bool> {
    let state = &run.state;
    let source = strip_comments(code);
    let src = source.as_str();
    let lines: Vec<&str> = stdout.trim_end_matches(['\r', '\n']).lines().map(str::trim_end).collect();
    let end = final_pos(run);
    match id {
        "hello-farm" => vec![same_lines(&lines, &["Hello, Farm!"]), matches(src, r###"\bprintln\s*!"###)],
        "first-move" => vec![
        same_lines(&lines, &["x=1 y=0"]),
        end.0 == 1 && end.1 == 0,
        matches(src, r###"\bmove_dir\s*\("###) && matches(src, r###"Direction::East"###),
      ],
        "order-comments" => vec![
        same_lines(&lines, &["1,1"]),
        end.0 == 1 && end.1 == 1,
        stat_of(state, "moves") == 2,
        code.contains("//"),
      ],
        "wrap-around" => vec![
        same_lines(&lines, &["x=2 y=3"]),
        end.0 == 2 && end.1 == 3,
        stat_of(state, "moves") == 3,
      ],
        "for-range" => vec![
      same_lines(&lines, &["x=0 y=0"]),
      stat_of(state, "moves") == 8,
      matches(src, r###"\bfor\s+_\s+in\s+0\s*\.\.\s*8\b"###),
    ],
        "mutable-counter" => vec![
      same_lines(&lines, &["moves=10"]),
      stat_of(state, "moves") == 10,
      matches(src, r###"\blet\s+mut\s+count\b"###),
    ],
        "inclusive-sum" => vec![same_lines(&lines, &["sum=15"]), matches(src, r###"\.\.="###)],
        "nested-tiles" => vec![
      same_lines(&lines, &["hay=16"]),
      hay_of(state) == 16 && stat_of(state, "total_harvests") == 16,
      stat_of(state, "tills") == 16 && stat_of(state, "plants_planted") == 16,
      all_ground(state, "soil") && planted_everywhere(state, "grass"),
      count_matches(src, r###"\bfor\b"###) >= 2,
    ],
        "while-wait" => vec![
      same_lines(&lines, &["harvested: 1"]),
      hay_of(state) == 1 && stat_of(state, "total_harvests") == 1,
      matches(src, r###"\bwhile\b"###),
    ],
        "nested-harvest" => vec![
      same_lines(&lines, &["hay=4"]),
      hay_of(state) == 4 && stat_of(state, "total_harvests") == 4,
      count_matches(src, r###"\bfor\b"###) >= 2,
    ],
        "if-harvest" => vec![
      same_lines(&lines, &["hay=2"]),
      hay_of(state) == 2 && stat_of(state, "total_harvests") == 2,
      stat_of(state, "tills") == 2 && stat_of(state, "plants_planted") == 2,
      plant_at(state, 1, 0).is_none() &&
        plant_at(state, 3, 0).is_none() &&
        tile_at(state, 1, 0).is_some_and(|t| t.ground == Ground::Soil) &&
        tile_at(state, 3, 0).is_some_and(|t| t.ground == Ground::Soil),
      matches(src, r###"\bif\s+can_harvest\s*\(\s*\)"###),
    ],
        "if-else-ground" => vec![
      same_lines(&lines, &["grassland", "soil", "soil", "grassland"]),
      matches(src, r###"get_ground_type\s*\(\s*\)"###),
      matches(src, r###"\bif\b"###) && matches(src, r###"\belse\b"###),
      stat_of(state, "moves") >= 4,
    ],
        "and-logic" => vec![
      same_lines(&lines, &["count=2 hay=2"]),
      hay_of(state) == 2 && stat_of(state, "total_harvests") == 2,
      plant_at(state, 1, 0) == Some("grass"),
      matches(src, r###"&&"###),
    ],
        "else-if-appraiser" => vec![
      same_lines(&lines, &["grass", "root", "empty", "growing"]),
      matches(src, r###"can_harvest\s*\(\s*\)"###),
      matches(src, r###"\belse\s+if\b"###) && matches(src, r###"\belse\b"###),
      matches(src, r###"get_entity_type\s*\(\s*\)"###),
    ],
        "match-entity" => vec![
      same_lines(&lines, &["cut", "chop", "pick", "leave"]),
      hay_of(state) == 1 &&
        item_of(state, "wood") == 2 &&
        item_of(state, "carrot") == 1 &&
        stat_of(state, "total_harvests") == 3,
      matches(src, r###"\bmatch\b"###) &&
        matches(src, r###"Some\s*\(\s*Entity::Tree\s*\)"###) &&
        matches(src, r###"Some\s*\(\s*Entity::Carrot\s*\)"###),
    ],
        "break-water" => vec![
        same_lines(&lines, &["dry at x=2"]),
        matches(src, r###"\bbreak\b"###),
        end.0 == 2 && end.1 == 0,
        matches(src, r###"get_water\s*\(\s*\)"###),
      ],
        "typed-arithmetic" => vec![
      same_lines(&lines, &["total=30.0"]),
      matches(src, r###"\bas\s+f64\b"###),
      matches(src, r###"num_items\s*\(\s*Item::Hay\s*\)"###) && hay_of(state) == 12,
    ],
        "fn-greet" => vec![
      same_lines(&lines, &["Hello, Rust!", "Hello, Farmer!"]),
      matches(src, r###"\bfn\s+greet\s*\(\s*\w+\s*:\s*&str\s*\)"###),
      count_matches(src, r###"\bgreet\s*\("###) >= 3,
    ],
        "fn-harvest-if-ready" => vec![
      same_lines(&lines, &["harvested=3"]),
      hay_of(state) == 3 && stat_of(state, "total_harvests") == 3,
      matches(src, r###"\bfn\s+harvest_if_ready\s*\(\s*\)\s*->\s*bool\b"###),
      plant_at(state, 0, 0) == Some("grass"),
    ],
        "fn-silo-value" => vec![
      same_lines(&lines, &["total=30"]),
      matches(src, r###"\bfn\s+silo_value\s*\(\s*hay\s*:\s*u64\s*,\s*price\s*:\s*u64\s*\)\s*->\s*u64\b"###),
      matches(src, r###"(\bhay\s*\*\s*price\b|\bprice\s*\*\s*hay\b)"###),
    ],
        "tuple-field-info" => vec![
      same_lines(&lines, &["4x4 has 16 tiles", "8x8 has 64 tiles"]),
      matches(src, r###"->\s*\(\s*u32\s*,\s*u32\s*\)"###),
      matches(src, r###"\blet\s*\(\s*\w+\s*,\s*\w+\s*\)\s*="###),
      matches(src, r###"get_world_size\s*\(\s*\)"###),
    ],
        "triangular" => vec![
      same_lines(&lines, &["T(10) = 55", "T(100) = 5050"]),
      matches(src, r###"\bfn\s+triangular\s*\(\s*n\s*:\s*u64\s*\)\s*->\s*u64\b"###),
      matches(src, r###"1\s*\.\.=\s*n"###),
    ],
        "array-ledger" => vec![
      same_lines(&lines, &["first=4 last=7 total=25"]),
      matches(src, r###"\[\s*u64\s*;\s*4\s*\]"###),
      matches(src, r###"\bfor\b|\.iter\s*\(|\.sum\s*\("###),
    ],
        "vec-log" => vec![
      same_lines(&lines, &["[1, 2, 3] len=3 last=3"]),
      hay_of(state) == 3 && stat_of(state, "total_harvests") == 3,
      matches(src, r###"Vec\s*(::)?\s*<\s*u64\s*>"###),
      matches(src, r###"\.push\s*\("###),
    ],
        "string-banner" => vec![
      same_lines(&lines, &["== FARM | RUST ==", "== CROP | HAY =="]),
      matches(src, r###"\bfn\s+banner\s*\([^)]*&\s*str[^)]*&\s*str[^)]*\)\s*->\s*String"###),
      matches(src, r###"\bformat\s*!"###) && matches(src, r###"\.push_str\s*\("###),
    ],
        "iterator-chain" => vec![
      same_lines(&lines, &["big=40 total=35 count=2"]),
      matches(src, r###"\.iter\s*\(\s*\)"###) &&
        matches(src, r###"\.filter\s*\("###) &&
        matches(src, r###"\.map\s*\("###),
      matches(src, r###"\.sum\s*\(\s*\)"###) && matches(src, r###"\.count\s*\(\s*\)"###),
    ],
        "hashmap-entry" => vec![
      same_lines(&lines, &["grass=2 carrot=1 tree=0"]),
      matches(src, r###"\bHashMap\b"###),
      matches(src, r###"\.entry\s*\("###) && matches(src, r###"\.or_insert\s*\(\s*0\s*\)"###),
    ],
        "hashset-unique" => vec![
      same_lines(&lines, &["unique=3 sorted=[4, 7, 9]"]),
      matches(src, r###"\bHashSet\b"###) && matches(src, r###"\.collect\s*\("###),
      matches(src, r###"\.sort\s*\(\s*\)"###),
    ],
        "if-let-option" => vec![
      same_lines(&lines, &["crop: Grass", "crop: Carrot", "crop: Tree", "planted=3"]),
      matches(src, r###"\bif\s+let\s+Some\s*\("###),
      matches(src, r###"\{:\?\}"###),
    ],
        "struct-plot" => vec![
      same_lines(&lines, &["Plot(2,3) hay=6 value=12"]),
      matches(src, r###"\bstruct\s+Plot\b"###) && matches(src, r###"\bimpl\s+Plot\b"###),
      matches(src, r###"fn\s+hay\s*\(\s*&self\s*\)"###) &&
        matches(src, r###"fn\s+value\s*\(\s*&self\s*\)"###),
    ],
        "result-parse" => vec![
      same_lines(&lines, &["ok=42", "err=bad"]),
      matches(src, r###"Result\s*<\s*u64\s*,\s*&\s*'static\s+str\s*>"###),
      matches(src, r###"\bmatch\b"###) && matches(src, r###"\bErr\s*\("###),
    ],
        "recursive-triangular" => vec![
      same_lines(&lines, &["T(10) = 55", "T(100) = 5050"]),
      matches(src, r###"triangular\s*\(\s*n\s*-\s*1\s*\)"###),
      matches(src, r###"n\s*==\s*0"###),
    ],
        "closures-leaderboard" => vec![
      same_lines(&lines, &["1. Fern 30", "2. Reed 30", "3. Bracken 21"]),
      matches(src, r###"\.sort_by\s*\(\s*\|"###),
      matches(src, r###"\.enumerate\s*\(\s*\)"###),
    ],
        "spawn-drones" => vec![
      same_lines(&lines, &["hay=4"]),
      hay_of(state) == 4 && stat_of(state, "total_harvests") == 4,
      run.meta.time_end <= 1.3,
      matches(src, r###"\bspawn_drone\s*\("###) && matches(src, r###"\bjoin\s*\(\s*\)"###),
    ],
        "capstone-tend-tile" => vec![
      same_lines(&lines, &["harvested=2 planted=4"]),
      hay_of(state) == 2 &&
        stat_of(state, "total_harvests") == 2 &&
        stat_of(state, "plants_planted") == 4,
      matches(src, r###"\bfn\s+tend_tile\s*\(\s*\)\s*->\s*\(\s*u64\s*,\s*u64\s*\)"###) &&
        matches(src, r###"\blet\s*\(\s*\w+\s*,\s*\w+\s*\)\s*=\s*tend_tile\s*\(\s*\)"###),
      all_ground(state, "soil") && planted_everywhere(state, "grass") &&
        matches(src, r###"plant\s*\(\s*Entity::Grass\s*\)"###),
    ],
        "first-cut" => vec![item_of(state, "hay") >= 4 && stat_of(state, "total_harvests") >= 4, none_planted(state)],
        "till-and-sow" => vec![all_ground(state, "soil"), planted_everywhere(state, "grass"), stat_of(state, "tills") >= 4 && stat_of(state, "plants_planted") >= 4],
        "ripen-check" => vec![lines.contains(&"harvested=2"), hay_of(state) == 2 && stat_of(state, "total_harvests") == 2, matches(src, r###"can_harvest\s*\("###)],
        "double-row" => vec![hay_of(state) >= 16 && stat_of(state, "total_harvests") >= 16, none_planted(state)],
        "first-furrow" => vec![stat_of(state, "plants_planted") >= 4, all_ground(state, "soil"), harvested_of(state, "carrot") >= 8 && item_of(state, "carrot") >= 8 && stat_of(state, "total_harvests") >= 4],
        "half-grown" => vec![hay_of(state) >= 4 && stat_of(state, "total_harvests") >= 4, none_planted(state), matches(src, r###"while\s*!\s*can_harvest\s*\(\s*\)"###)],
        "square-dance" => vec![hay_of(state) >= 64 && harvested_of(state, "hay") >= 64, stat_of(state, "plants_planted") >= 32, planted_everywhere(state, "grass")],
        "sprout-sprint" => vec![hay_of(state) >= 80 && harvested_of(state, "hay") >= 80, stat_of(state, "plants_planted") >= 16, run.meta.time_end <= 45.0],
        "timber-line" => vec![stat_of(state, "plants_planted") >= 16 && item_of(state, "wood") >= 32, harvested_of(state, "wood") >= 32 && stat_of(state, "total_harvests") >= 16],
        "watered-clock" => vec![item_of(state, "carrot") >= 8 && stat_of(state, "total_harvests") >= 4, run.meta.time_end <= 9.5, matches(src, r###"use_item\s*\(\s*Item::Water\s*\)"###)],
        "weird-harvest" => vec![item_of(state, "carrot") >= 8 && stat_of(state, "total_harvests") >= 4, item_of(state, "weird_substance") >= 4 && stat_of(state, "total_harvests") >= 4],
        "pumpkin-square" => vec![stat_of(state, "max_fusion") >= 4, stat_of(state, "total_harvests") >= 1 && harvested_of(state, "pumpkin") >= 8 && item_of(state, "pumpkin") >= 8],
        "power-plant" => vec![stat_of(state, "plants_planted") >= 16, item_of(state, "power") >= 64 && stat_of(state, "total_harvests") >= 16],
        "royal-petals" => vec![stat_of(state, "total_harvests") >= 16 && none_planted(state), item_of(state, "power") >= 240 && harvested_of(state, "power") >= 240, matches(src, r###"measure\s*\("###)],
        "companion-order" => vec![item_of(state, "hay") >= 24 && harvested_of(state, "hay") >= 24, item_of(state, "carrot") >= 16 && harvested_of(state, "carrot") >= 16 && stat_of(state, "total_harvests") >= 16, matches(src, r###"get_companion\s*\("###)],
        "expand-line" => vec![state.level(Unlock::Expand) >= 2 && state.size == 4 && stat_of(state, "unlocks_bought") >= 1, item_of(state, "hay") >= 48 && stat_of(state, "total_harvests") >= 16],
        "cactus-chain" => vec![
      stat_of(state, "best_chain") >= 16 && stat_of(state, "total_harvests") >= 1,
      item_of(state, "cactus") >= 240 && harvested_of(state, "cactus") >= 240,
      none_planted(state),
    ],
        "cactus-sort" => vec![
      stat_of(state, "best_chain") >= 16 && stat_of(state, "total_harvests") >= 1,
      item_of(state, "cactus") >= 374 && harvested_of(state, "cactus") >= 374,
      none_planted(state),
    ],
        "drone-squad" => vec![
      harvested_of(state, "hay") >= 64 && stat_of(state, "total_harvests") >= 64,
      hay_of(state) >= 64 && run.meta.time_end <= 13.0,
      matches(src, r###"\bspawn_drone\s*\("###) && matches(src, r###"\bjoin\s*\(\s*\)"###),
    ],
        "maze-runner" => vec![
      stat_of(state, "mazes_solved") >= 1,
      item_of(state, "gold") >= 80 && harvested_of(state, "gold") >= 80,
      matches(src, r###"use_item\s*\(\s*Item::WeirdSubstance\s*\)"###),
    ],
        "rotation-run" => vec![
      harvested_of(state, "carrot") >= 48 && item_of(state, "carrot") >= 48,
      stat_of(state, "rotated_harvests") >= 16,
    ],
        "frontier-8x8" => vec![
      state.level(Unlock::Expand) >= 3 && state.size == 8,
      hay_of(state) >= 192 && harvested_of(state, "hay") >= 192 && stat_of(state, "total_harvests") >= 64,
    ],
        "great-pumpkin" => vec![
      stat_of(state, "max_fusion") >= 9,
      harvested_of(state, "pumpkin") >= 54 && item_of(state, "pumpkin") >= 54 && stat_of(state, "total_harvests") >= 1,
    ],
        "drone-farm" => vec![
      harvested_of(state, "hay") >= 192 && stat_of(state, "total_harvests") >= 64,
      stat_of(state, "tills") >= 64 && stat_of(state, "plants_planted") >= 64,
      hay_of(state) >= 192 && run.meta.time_end <= 33.0,
    ],
        "cactus-crown" => vec![
      stat_of(state, "best_chain") >= 32 && stat_of(state, "total_harvests") >= 2,
      item_of(state, "cactus") >= 960 && harvested_of(state, "cactus") >= 960,
      none_planted(state),
    ],
        "guild-harvest" => vec![
      hay_of(state) >= 160 && harvested_of(state, "hay") >= 160,
      item_of(state, "carrot") >= 96 && harvested_of(state, "carrot") >= 96 && stat_of(state, "total_harvests") >= 64,
    ],
        "maze-architect" => vec![
      stat_of(state, "mazes_solved") >= 1 && item_of(state, "weird_substance") == 0,
      item_of(state, "gold") >= 320 && harvested_of(state, "gold") >= 320,
      matches(src, r###"use_item\s*\(\s*Item::WeirdSubstance\s*\)"###),
    ],
        "drone-armada" => vec![
      harvested_of(state, "hay") >= 512 && hay_of(state) >= 512 && stat_of(state, "total_harvests") >= 256,
      run.meta.time_end <= 23.0,
      matches(src, r###"\bspawn_drone\s*\("###) && matches(src, r###"\bjoin\s*\(\s*\)"###),
    ],
        "double-rotation" => vec![
      harvested_of(state, "carrot") >= 64 && stat_of(state, "rotated_harvests") >= 16,
      harvested_of(state, "hay") >= 64 && item_of(state, "hay") >= 64,
      stat_of(state, "rotated_harvests") >= 32 &&
        matches(src, r###"\btill\s*\("###) &&
        matches(src, r###"plant\s*\(\s*Entity::Grass\s*\)"###),
    ],
        "cactus-master" => vec![
      stat_of(state, "best_chain") >= 16 && stat_of(state, "total_harvests") >= 1,
      item_of(state, "cactus") >= 374 && harvested_of(state, "cactus") >= 374,
      none_planted(state) && count_matches(src, r###"\bswap\s*\("###) >= 2,
    ],
        "frontier-16" => vec![
      state.level(Unlock::Expand) >= 4 && state.size == 16,
      hay_of(state) >= 1024 && harvested_of(state, "hay") >= 1024 && stat_of(state, "total_harvests") >= 256,
      run.meta.time_end <= 46.0,
    ],
        "solar-guild" => vec![
      item_of(state, "power") >= 1240 && harvested_of(state, "power") >= 1240,
      item_of(state, "carrot") >= 96 && harvested_of(state, "carrot") >= 96 && stat_of(state, "total_harvests") >= 64,
      none_planted(state),
    ],
        _ => vec![],
    }
}
