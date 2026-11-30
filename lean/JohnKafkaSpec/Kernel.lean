import JohnKafkaSpec.Policy

open JohnKafkaSpec

private def parseBool (s : String) : Option Bool :=
  match s with
  | "true" | "1" => some true
  | "false" | "0" => some false
  | _ => none

private def parseSurface (s : String) : Option Surface :=
  match s with
  | "edit" => some .edit
  | "streaming" => some .streaming
  | "non_streaming" | "non-streaming" => some .nonStreaming
  | _ => none

private def formatAction (a : Action) : String :=
  match a with
  | .allow => "allow"
  | .logOnly => "log_only"
  | .block => "block"
  | .rewriteCandidate => "rewrite_candidate"

def main (args : List String) : IO UInt32 := do
  match args with
  | ["--version"] | ["-V"] =>
    IO.println "john-kafka-kernel 0.1.1"
    return 0
  | ["self-check"] =>
    let a1 := decideSurfaceAction .streaming 5 10
    let a2 := decideSurfaceAction .edit 1 0
    let a3 := decideSurfaceAction .nonStreaming 1 0
    let rOk := admitRewrite {
      hardBanCount := 0, numbersOk := true, urlsOk := true, pathsOk := true,
      shasOk := true, codeSpansOk := true, negationOk := true, firstPersonOk := true
    }
    let rBad := admitRewrite {
      hardBanCount := 0, numbersOk := true, urlsOk := true, pathsOk := true,
      shasOk := true, codeSpansOk := true, negationOk := false, firstPersonOk := true
    }
    let pOk := admitRulePromotion { passFalsePositives := 0, failTruePositives := 1, passTotal := 50, failTotal := 25 }
    let pBad := admitRulePromotion { passFalsePositives := 1, failTruePositives := 25, passTotal := 50, failTotal := 25 }
    if a1 == .logOnly && a2 == .block && a3 == .rewriteCandidate && rOk && !rBad && pOk && !pBad then
      IO.println "KERNEL_OK"
      return 0
    else
      IO.eprintln "KERNEL_SELF_CHECK_FAILED"
      return 1
  | ["surface", surfStr, hbStr, synStr] =>
    match parseSurface surfStr, hbStr.toNat?, synStr.toNat? with
    | some surf, some hb, some syn =>
      IO.println (formatAction (decideSurfaceAction surf hb syn))
      return 0
    | _, _, _ =>
      IO.eprintln "INVALID_SURFACE_ARGS"
      return 2
  | ["rewrite", hbStr, nStr, uStr, pStr, sStr, cStr, negStr, fpStr] =>
    match hbStr.toNat?, parseBool nStr, parseBool uStr, parseBool pStr,
          parseBool sStr, parseBool cStr, parseBool negStr, parseBool fpStr with
    | some hb, some n, some u, some p, some s, some c, some neg, some fp =>
      let ok := admitRewrite {
        hardBanCount := hb, numbersOk := n, urlsOk := u, pathsOk := p,
        shasOk := s, codeSpansOk := c, negationOk := neg, firstPersonOk := fp
      }
      IO.println (if ok then "admit" else "reject")
      return 0
    | _, _, _, _, _, _, _, _ =>
      IO.eprintln "INVALID_REWRITE_ARGS"
      return 2
  | ["promote", fpStr, tpStr, pTotStr, fTotStr] =>
    match fpStr.toNat?, tpStr.toNat?, pTotStr.toNat?, fTotStr.toNat? with
    | some fp, some tp, some pTot, some fTot =>
      let ok := admitRulePromotion {
        passFalsePositives := fp, failTruePositives := tp,
        passTotal := pTot, failTotal := fTot
      }
      IO.println (if ok then "promote" else "reject")
      return 0
    | _, _, _, _ =>
      IO.eprintln "INVALID_PROMOTE_ARGS"
      return 2
  | _ =>
    IO.eprintln "USAGE: john-kafka-kernel <self-check|surface|rewrite|promote> ..."
    return 2
