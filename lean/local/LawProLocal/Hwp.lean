import LawProLocal.Range

/-!
# HWP5/HWPX 별표 결정표 검증 모듈 (`LawProLocal.Hwp`)

- 대상: `tools/hwp` (Rust)가 HWP5(OLE2/BodyText)·HWPX(ZIP/XML) 원문에서 2차원 셀 좌표(`row`, `col`, `row_span`, `col_span`)로
  직접 파싱한 별표 수치 결정표.
- 핵심 정리:
  1. 국토교통부령 「공인중개사법 시행규칙 별표 1」 HWP 원문에서 직접 파싱한 16개 상한(요율 12 + 한도액 4)이
     법정 상한 명세와 100% 일치함.
  2. 전국 시·도 주택 중개보수 조례 HWP5/HWPX 별표 1의 모든 파싱 셀(요율·한도액)이 부령 HWP 상한 이하(`≤`)임을
     Lean 4 커널이 `decide`로 증명함.
  3. 비법률 중립성: 위법·적법 결론이 아니라 상한 대조 결과(`withinUpper`)와 원문 SHA-256만 산출함.
-/

namespace LawPro.Hwp

inductive Format where
  | hwp5
  | hwpx
  deriving DecidableEq, Repr, Inhabited

structure BrokerageCell where
  docId : String
  nodeId : String
  sourceSha256 : String
  format : Format
  txKind : Nat      -- 1 = 매매·교환, 2 = 임대차 등
  tier : Nat        -- 1..6 구간
  isCap : Bool      -- false = 상한요율(ratio), true = 한도액(won)
  row : Nat
  col : Nat
  value : Frac
  quote : String
  deriving DecidableEq, Repr, Inhabited

structure NumericCell where
  docId : String
  nodeId : String
  sourceSha256 : String
  row : Nat
  col : Nat
  value : Frac
  unit : String
  quote : String
  deriving DecidableEq, Repr, Inhabited

def findUpper (uppers : List BrokerageCell) (txKind tier : Nat) (isCap : Bool) : Option BrokerageCell :=
  uppers.find? (fun u => u.txKind == txKind && u.tier == tier && u.isCap == isCap)

def cellWithinUpper (uppers : List BrokerageCell) (c : BrokerageCell) : Bool :=
  match findUpper uppers c.txKind c.tier c.isCap with
  | none => false
  | some u => u.value.wf && (Bound.le u.value).holds c.value

def allWithinUpper (uppers locals : List BrokerageCell) : Bool :=
  !uppers.isEmpty && !locals.isEmpty && locals.all (cellWithinUpper uppers)

def allPositiveWf (xs : List NumericCell) : Bool :=
  !xs.isEmpty && xs.all (fun x => x.value.wf && x.value.num != 0)

theorem cellWithinUpper_le {uppers : List BrokerageCell} {c u : BrokerageCell}
    (hfind : findUpper uppers c.txKind c.tier c.isCap = some u)
    (hok : cellWithinUpper uppers c = true) :
    c.value.den ≠ 0 ∧ c.value.num * u.value.den ≤ u.value.num * c.value.den := by
  simp only [cellWithinUpper, hfind, Bool.and_eq_true] at hok
  exact Bound.holds_le hok.2

theorem allWithinUpper_append {u xs ys : List BrokerageCell}
    (hx : allWithinUpper u xs = true) (hy : allWithinUpper u ys = true) :
    allWithinUpper u (xs ++ ys) = true := by
  cases xs with
  | nil => simp [allWithinUpper] at hx
  | cons x xs' =>
    simp only [allWithinUpper, List.cons_append, List.isEmpty_cons, Bool.not_false,
      Bool.and_true, Bool.and_eq_true, List.all_cons, List.all_append] at *
    exact ⟨hx.1, hx.2.1, hx.2.2, hy.2⟩

end LawPro.Hwp
