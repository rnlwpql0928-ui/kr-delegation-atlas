import TaxCus.Bracket

/-!
# 누진표 확인 시험

손으로 쓴 작은 표로 확인 함수가 참·거짓을 바르게 가르는지 커널로 본다. 값은 실제 법령이 아니라 시험용이다.
확인마다 성립하는 예와 성립하지 않는 예가 하나 이상 있다.
-/

namespace TaxCus.BracketTest
open TaxCus

/-- 바른 표: 100 이하 10%, 100 초과 300 이하 10 + 20%, 300 초과 50 + 30%. -/
def good : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := some 300, hiIncl := true, base := 10, rate := ⟨20, 100⟩, anchor := 100, anchorStated := true },
    { lo := 300, loIncl := false, hi := none, hiIncl := true, base := 50, rate := ⟨30, 100⟩, anchor := 300, anchorStated := true } ]

example : wf good = true := by decide +kernel
example : cont good = true := by decide +kernel
example : anchorsOk good = true := by decide +kernel
example : ratesMono good = true := by decide +kernel
example : contBad 0 good = none := by decide +kernel
example (x : Nat) : ivCount (good.map Bracket.iv) x = 1 := wf_zero_exactlyOne (by decide) (by decide) x
example : (good.map Bracket.iv) = [⟨0, some 100⟩, ⟨101, some 300⟩, ⟨301, none⟩] := by decide +kernel

/-- 50 이상부터 시작하는 표: 바른 꼴이고 시작 금액은 50, 49는 어느 줄에도 없다. -/
def fromFifty : List Bracket :=
  [ { lo := 50, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 20, rate := ⟨10, 100⟩, anchor := 100, anchorStated := true } ]

example : wf fromFifty = true := by decide +kernel
example : startOf fromFifty = 50 := by decide +kernel
example : ivCount (fromFifty.map Bracket.iv) 49 = 0 := by decide +kernel
example (x : Nat) (hx : 50 ≤ x) : ivCount (fromFifty.map Bracket.iv) x = 1 := by
  rw [wf_exactlyOne (by decide) x]
  simp [startOf, Bracket.iv, fromFifty, hx]

/-- 경계 300을 두 줄이 다 담음(「이하」 다음 「이상」): ③이 깨진다. -/
def bothClosed : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 300, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 300, loIncl := true, hi := none, hiIncl := true, base := 30, rate := ⟨20, 100⟩, anchor := 300, anchorStated := true } ]

example : wf bothClosed = false := by decide +kernel
example : oneSided bothClosed = false := by decide +kernel

/-- 경계 300을 아무 줄도 담지 않음(「미만」 다음 「초과」): ①이 깨진다. -/
def gapAt : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 300, hiIncl := false, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 300, loIncl := false, hi := none, hiIncl := true, base := 30, rate := ⟨20, 100⟩, anchor := 300, anchorStated := true } ]

example : wf gapAt = false := by decide +kernel
example : ivCount (gapAt.map Bracket.iv) 300 = 0 := by decide +kernel

/-- 줄 사이에 구간이 빔(100 다음이 200부터): ①이 깨진다. -/
def hole : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 200, loIncl := false, hi := none, hiIncl := true, base := 10, rate := ⟨20, 100⟩, anchor := 200, anchorStated := true } ]

example : wf hole = false := by decide +kernel

/-- 누적 세액이 틀림(10이어야 할 자리에 12): ④가 깨지고, 처음 어긋난 줄이 1번(값 12, 계산 10)이다. -/
def badBase : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 12, rate := ⟨20, 100⟩, anchor := 100, anchorStated := true } ]

example : wf badBase = true := by decide +kernel
example : cont badBase = false := by decide +kernel
example : contBad 0 badBase = some (1, 12, 10) := by decide +kernel

/-- 세율 칸의 「초과하는 금액」 기준이 줄 경계와 다름: `anchorsOk`가 깨진다. -/
def badAnchor : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨10, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 10, rate := ⟨20, 100⟩, anchor := 120, anchorStated := true } ]

example : anchorsOk badAnchor = false := by decide +kernel

/-- 세율이 내려감: `ratesMono`가 깨진다. -/
def dropping : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 20, rate := ⟨10, 100⟩, anchor := 100, anchorStated := true } ]

example : ratesMono dropping = false := by decide +kernel

/-- ⑤ 10분의 1 표(경계 같고 세율·누적액 10분의 1): 성립. 누적액 하나를 틀리게 바꾸면 깨진다. -/
def goodTenth : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨1, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := some 300, hiIncl := true, base := 1, rate := ⟨2, 100⟩, anchor := 100, anchorStated := true },
    { lo := 300, loIncl := false, hi := none, hiIncl := true, base := 5, rate := ⟨3, 100⟩, anchor := 300, anchorStated := true } ]

example : scaledEq 10 good goodTenth = true := by decide +kernel

def badTenth : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨1, 100⟩, anchor := 0, anchorStated := true },
    { lo := 100, loIncl := false, hi := some 300, hiIncl := true, base := 1, rate := ⟨2, 100⟩, anchor := 100, anchorStated := true },
    { lo := 300, loIncl := false, hi := none, hiIncl := true, base := 6, rate := ⟨3, 100⟩, anchor := 300, anchorStated := true } ]

example : scaledEq 10 good badTenth = false := by decide +kernel
example : scaledBad 10 0 good badTenth = some 2 := by decide +kernel

/-- 이어진 두 줄은 경계값에서 같은 세액을 준다(`cont_boundary`의 쓰임). -/
example : (good.head!).taxAt 100 = 10 := by decide +kernel

/-- 금액 전체에 매기는 줄과 고정 금액 줄(상한)이 이어지는 표: 100 이하는 금액의 20%, 100 초과는 20. -/
def capped : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 20, rate := ⟨0, 1⟩, anchor := 100, anchorStated := false } ]

example : cont capped = true := by decide +kernel

/-- 최소 지급액 줄로 시작하는 표: 20 이하 4(고정), 20 초과는 금액의 20%. 경계 20에서 4 = 4라 이어진다. -/
def withFloor : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 20, hiIncl := true, base := 4, rate := ⟨0, 1⟩, anchor := 0, anchorStated := false },
    { lo := 20, loIncl := false, hi := none, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false } ]

example : cont withFloor = true := by decide +kernel
example : cont ([] : List Bracket) = false := by decide +kernel
example : anchorsOk capped = true := by decide +kernel

/-- 같은 표에서 상한을 25로 적으면 경계 100에서 20과 25로 갈린다. -/
def cappedBad : List Bracket :=
  [ { lo := 0, loIncl := true, hi := some 100, hiIncl := true, base := 0, rate := ⟨20, 100⟩, anchor := 0, anchorStated := false },
    { lo := 100, loIncl := false, hi := none, hiIncl := true, base := 25, rate := ⟨0, 1⟩, anchor := 100, anchorStated := false } ]

example : cont cappedBad = false := by decide +kernel
example : contBad 0 cappedBad = some (1, 25, 20) := by decide +kernel

end TaxCus.BracketTest
