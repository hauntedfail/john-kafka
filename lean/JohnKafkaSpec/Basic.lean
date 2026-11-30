namespace JohnKafkaSpec

inductive Surface where
  | edit
  | streaming
  | nonStreaming
  deriving DecidableEq, Repr

inductive Action where
  | allow
  | logOnly
  | block
  | rewriteCandidate
  deriving DecidableEq, Repr

inductive SpanExclusion where
  | none
  | codeFence
  | inlineCode
  | url
  | quotedMetadiscourse
  | compoundAllowlist
  deriving DecidableEq, Repr

structure RewriteInvariants where
  hardBanCount : Nat
  numbersOk : Bool
  urlsOk : Bool
  pathsOk : Bool
  shasOk : Bool
  codeSpansOk : Bool
  negationOk : Bool
  firstPersonOk : Bool
  deriving DecidableEq, Repr

structure EvalStats where
  passFalsePositives : Nat
  failTruePositives : Nat
  passTotal : Nat
  failTotal : Nat
  deriving DecidableEq, Repr

end JohnKafkaSpec
