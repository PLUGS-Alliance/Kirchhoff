# compress, proved: the attempt so far

Not built. `block.rt` states `compress`'s contract, that one block mixed into the state is `compress` of
`specs/Lib.antt` (FIPS 180-4, section 6.2.2, all of it: the schedule, 64 rounds and the final sum).
`Invariants.antt` gives its three loops' invariants. With them in `src/` and `proofs/`, and the ruleset
`(with_elements, at_take, written_next, get_or-take, get_or-append, ltb-eq-false_iff, ltb-eq-true_iff)`, the
first loop (W_0 to W_15, from the block's bytes) is proved, and three goals stay open:

- `loop-t-2-preserved`: W_t for t ≥ 16. The step needs `word (schedule t b) (t - 2)` read as `w[t - 2]`, from
  `schedule t b ≡ take t w`, `get_or-take` and the element's `get_elem?`, and the same for t − 7, t − 15, t − 16.
- `loop-r-preserved`: a round, which needs `w[r]` read as `word (schedule 64 b) r` the same way.
- `returns`: the final sum, from `r = 64` and `add_states`.

Each wants a short proof by hand in `proofs/`, chaining those lemmas, in place of the default tactic. Then
`digest`'s padding (section 5.1.1) and its loop over the blocks are the last two steps.
