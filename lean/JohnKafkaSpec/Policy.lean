import JohnKafkaSpec.Basic

namespace JohnKafkaSpec

def effectiveHardBan (excl : SpanExclusion) (rawHardBan : Bool) : Bool :=
  match excl with
  | .none => rawHardBan
  | _ => false

theorem exclusion_dominates_ban (excl : SpanExclusion) (rawHardBan : Bool)
    (h : excl ≠ .none) : effectiveHardBan excl rawHardBan = false := by
  cases excl with
  | none => exact False.elim (h rfl)
  | codeFence => rfl
  | inlineCode => rfl
  | url => rfl
  | quotedMetadiscourse => rfl
  | compoundAllowlist => rfl

def decideSurfaceAction (surface : Surface) (hardBanHits : Nat) (syntaxWeight : Nat) : Action :=
  match surface with
  | .edit =>
    if hardBanHits > 0 then .block
    else if syntaxWeight ≥ 2 then .logOnly
    else .allow
  | .streaming =>
    if hardBanHits > 0 || syntaxWeight ≥ 2 then .logOnly
    else .allow
  | .nonStreaming =>
    if hardBanHits > 0 then .rewriteCandidate
    else if syntaxWeight ≥ 2 then .logOnly
    else .allow

theorem streaming_never_blocks (h s : Nat) :
    decideSurfaceAction .streaming h s ≠ .block ∧
    decideSurfaceAction .streaming h s ≠ .rewriteCandidate := by
  dsimp only [decideSurfaceAction]
  split <;> simp

theorem edit_blocks_iff_hard_ban (h s : Nat) :
    decideSurfaceAction .edit h s = .block ↔ h > 0 := by
  unfold decideSurfaceAction
  by_cases hh : h > 0
  · simp [hh]
  · simp [hh]
    by_cases hs : s ≥ 2 <;> simp [hs]

theorem non_streaming_rewrites_iff_hard_ban (h s : Nat) :
    decideSurfaceAction .nonStreaming h s = .rewriteCandidate ↔ h > 0 := by
  unfold decideSurfaceAction
  by_cases hh : h > 0
  · simp [hh]
  · simp [hh]
    by_cases hs : s ≥ 2 <;> simp [hs]

def admitRewrite (inv : RewriteInvariants) : Bool :=
  (inv.hardBanCount == 0) &&
  inv.numbersOk &&
  inv.urlsOk &&
  inv.pathsOk &&
  inv.shasOk &&
  inv.codeSpansOk &&
  inv.negationOk &&
  inv.firstPersonOk

theorem rewrite_admissible_iff_all_invariants (inv : RewriteInvariants) :
    admitRewrite inv = true ↔
      (inv.hardBanCount = 0 ∧
       inv.numbersOk = true ∧
       inv.urlsOk = true ∧
       inv.pathsOk = true ∧
       inv.shasOk = true ∧
       inv.codeSpansOk = true ∧
       inv.negationOk = true ∧
       inv.firstPersonOk = true) := by
  unfold admitRewrite
  simp [Bool.and_eq_true, beq_iff_eq, and_assoc]

theorem nonzero_hard_ban_rejects_rewrite (inv : RewriteInvariants) (h : inv.hardBanCount > 0) :
    admitRewrite inv = false := by
  have hne : (inv.hardBanCount == 0) = false := by
    simp [Nat.ne_of_gt h]
  unfold admitRewrite
  simp [hne]

theorem broken_negation_rejects_rewrite (inv : RewriteInvariants) (h : inv.negationOk = false) :
    admitRewrite inv = false := by
  unfold admitRewrite
  simp [h]

theorem pronoun_drift_rejects_rewrite (inv : RewriteInvariants) (h : inv.firstPersonOk = false) :
    admitRewrite inv = false := by
  unfold admitRewrite
  simp [h]

def admitRulePromotion (st : EvalStats) : Bool :=
  (st.passFalsePositives == 0) &&
  decide (st.failTruePositives > 0) &&
  decide (st.passTotal > 0)

theorem promotion_requires_zero_fp (st : EvalStats) (h : admitRulePromotion st = true) :
    st.passFalsePositives = 0 := by
  unfold admitRulePromotion at h
  simp [Bool.and_eq_true, beq_iff_eq] at h
  exact h.1.1

theorem promotion_requires_tp (st : EvalStats) (h : admitRulePromotion st = true) :
    st.failTruePositives > 0 := by
  unfold admitRulePromotion at h
  simp [Bool.and_eq_true] at h
  exact h.1.2

theorem nonzero_fp_blocks_promotion (st : EvalStats) (h : st.passFalsePositives > 0) :
    admitRulePromotion st = false := by
  have hne : (st.passFalsePositives == 0) = false := by
    simp [Nat.ne_of_gt h]
  unfold admitRulePromotion
  simp [hne]

end JohnKafkaSpec
