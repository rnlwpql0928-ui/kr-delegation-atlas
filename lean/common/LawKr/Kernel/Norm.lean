import LawKr.Kernel.Basic

/-!
# 규칙

꼴은 `lexifina/lean-us-law`(CC0-1.0)의 `UsLaw/Kernel/Norm.lean`을 따른다. `Norm`은 한 자리(항·호·목)가 정하는
규칙 하나다: 누가 지는지, 무엇을 요구·허용·하는지, 어떤 조건과 예외에서, 언제, 얼마, 정의가 미치는 범위.
기대는 조문을 Lean 자리(`refs`)로 인용하므로 없는 조문을 가리키는 규칙은 빌드되지 않는다. `quote`는 그 자리의
글을 법제처 웹 화면 글 그대로 옮긴 것이다(생성할 때 원문과 기계 대조).

규칙의 내용(누가 무엇을)은 글을 읽은 것이고 증명이 아니다. 정리가 보장하는 것은 규칙이 붙은 자리와 인용한
자리가 있다는 것(`Coverage.ok`), 글이 있는 자리마다 항목이 있다는 것(`Coverage.complete`)이다.
-/

namespace LawKr

/-- 규칙 종류: 의무·금지·허용·권한·권리·면제·정의·벌칙·효과·설치·위임·절차·목적·기타. -/
inductive NKind where
  | duty | prohibition | permission | power | right | exemption | definition | penalty | effect
  | establishment | delegation | procedure | purpose | other
  deriving DecidableEq, Repr, Inhabited

structure Norm where
  kind : NKind
  who : String
  what : String
  cond : List String := []
  exc : List String := []
  when : String := ""
  amt : String := ""
  scope : String := ""
  refs : List Loc := []
  quote : String
  deriving Repr, Inhabited

/-- 자리 하나와 그 자리가 정하는 규칙들(`read = false`: 아직 읽지 않음, 어느 쪽 주장도 없음). -/
structure Item where
  loc : Loc
  rules : List Norm
  read : Bool := true
  deriving Repr, Inhabited

/-- `xs`가 `ys` 안에 차례대로 나온다. -/
def subseq : List (Option Nat) → List (Option Nat) → Bool
  | [], _ => true
  | _ :: _, [] => false
  | a :: as, b :: bs => if a == b then subseq as bs else subseq (a :: as) bs

structure Coverage where
  sec : Sec
  items : List Item
  /-- 자기 글이 있는 자리들의 위치, 차례대로(`none`: 조 자신의 글) -/
  worded : List (Option Nat)
  deriving Repr, Inhabited

/-- 항목마다 이 조의 있는 자리에 붙어 있고, 규칙이 인용한 자리가 모두 있다. -/
def Coverage.ok (c : Coverage) : Bool :=
  c.items.all (fun it => it.loc.sec.id == c.sec.id && it.loc.valid && it.rules.all (fun n => n.refs.all Loc.valid))

/-- 글이 있는 자리마다 항목이 차례대로 있다. -/
def Coverage.complete (c : Coverage) : Bool :=
  subseq c.worded (c.items.map (fun it => it.loc.idx))

/-- 글이 있는 자리마다 항목이 있고, 그 항목을 모두 읽었다. -/
def Coverage.allRead (c : Coverage) : Bool := c.items.all (fun it => it.read)

end LawKr
