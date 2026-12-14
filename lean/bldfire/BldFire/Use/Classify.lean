import BldFire.Core.Cond

/-!
# 용도 분류 표 — 한 표의 칸 나눔과 두 표의 대응

건축법 시행령 별표 1(용도별 건축물의 종류)과 소방시설법 시행령 별표 2(특정소방대상물)는 같은 용도(예: 공연장)를
「같은 건축물에 해당 용도로 쓰는 바닥면적의 합계」 문턱으로 근린생활시설과 다른 호에 나눈다.

- 칸 하나(`URow`): 그 용도가 어느 분류(호)로 가는지와 조건. 분류는 수 번호(`cls`)로 둔다(`decide`가 글자 비교를
  하지 않게). 번호와 호 이름의 대응은 `Tables.lean`의 이름 붙은 상수에 있다.
- 「~에 해당하지 아니하는 것」은 상대 칸 조건의 `not`으로 그대로 옮긴다.
- 분류 단위 검사: 참인 칸들의 분류가 정확히 하나(`oneClass`). 같은 분류로 가는 칸 둘이 겹쳐도(예: 소방 별표 2
  제2호가목과 사목이 둘 다 근린생활시설) 겹침으로 세지 않는다.
- 두 표 대응 검사(`agree`): 앞 `nb`칸은 건축, 뒤는 소방. 건축 쪽 분류를 대응표(`bmap`)로 소방 분류 번호로 옮겨
  소방 쪽 분류와 같은지 본다. 어느 한쪽이 분류를 못 내면(빈칸) 대응 검사는 그 경우를 따지지 않는다(빈칸은
  `oneClass`가 따로 잡는다).
-/

namespace BldFire

structure URow where
  /-- 별표 안 자리(예: 「별표1 4.가」). -/
  key : String
  /-- 분류 번호. -/
  cls : Nat
  cond : Cond
  /-- 원문 발췌(띄어쓰기는 원문대로, 줄바꿈만 붙임). -/
  quote : String
  deriving Repr, Inhabited

/-- 참인 칸들의 분류 번호(중복 제거). -/
def hitClasses (cls : List Nat) (bs : List Bool) : List Nat :=
  (((cls.zip bs).filter (fun p => p.2)).map (fun p => p.1)).eraseDups

/-- 분류가 정확히 하나. -/
def oneClass (cls : List Nat) (bs : List Bool) : Bool := (hitClasses cls bs).length == 1

/-- 분류가 하나 이상(빈칸 없음). -/
def someClass (cls : List Nat) (bs : List Bool) : Bool := decide (1 ≤ (hitClasses cls bs).length)

/-- 분류가 하나 이하(서로 다른 분류로의 겹침 없음). -/
def atMostOneClass (cls : List Nat) (bs : List Bool) : Bool := decide ((hitClasses cls bs).length ≤ 1)

/-- 두 표 대응: 양쪽이 각각 분류를 하나씩 낼 때, 건축 분류를 옮긴 번호가 소방 분류와 같다. -/
def agree (bcls fcls : List Nat) (bmap : Nat → Nat) (bs : List Bool) : Bool :=
  let b := hitClasses bcls (bs.take bcls.length)
  let f := hitClasses fcls (bs.drop bcls.length)
  match b, f with
  | [x], [y] => bmap x == y
  | _, _ => true

/-- 한 용도의 두 표 칸. -/
structure UseCase where
  name : String
  b : List URow
  f : List URow
  deriving Repr, Inhabited

def UseCase.bconds (u : UseCase) : List Cond := u.b.map (·.cond)
def UseCase.fconds (u : UseCase) : List Cond := u.f.map (·.cond)
def UseCase.bcls (u : UseCase) : List Nat := u.b.map (·.cls)
def UseCase.fcls (u : UseCase) : List Nat := u.f.map (·.cls)

/-- 건축 표 칸 나눔 검사. -/
def UseCase.bTiles (u : UseCase) : Bool := checkAll u.bconds (oneClass u.bcls)
/-- 소방 표 칸 나눔 검사. -/
def UseCase.fTiles (u : UseCase) : Bool := checkAll u.fconds (oneClass u.fcls)
/-- 두 표 대응 검사. -/
def UseCase.agrees (u : UseCase) (bmap : Nat → Nat) : Bool :=
  checkAll (u.bconds ++ u.fconds) (agree u.bcls u.fcls bmap)

/-- 검사가 참이면 모든 경우에 대해 성립한다(엔진 정리를 그대로 옮김). -/
theorem UseCase.bTiles_sound (u : UseCase) (h : u.bTiles = true) (e : Env) :
    oneClass u.bcls (sig u.bconds e) = true :=
  checkAll_sound _ _ h e

theorem UseCase.fTiles_sound (u : UseCase) (h : u.fTiles = true) (e : Env) :
    oneClass u.fcls (sig u.fconds e) = true :=
  checkAll_sound _ _ h e

theorem UseCase.agrees_sound (u : UseCase) (bmap : Nat → Nat) (h : u.agrees bmap = true) (e : Env) :
    agree u.bcls u.fcls bmap (sig (u.bconds ++ u.fconds) e) = true :=
  checkAll_sound _ _ h e

/-- 한 경우에서 건축 쪽 분류들. -/
def UseCase.bAt (u : UseCase) (e : Env) : List Nat := hitClasses u.bcls (sig u.bconds e)
/-- 한 경우에서 소방 쪽 분류들. -/
def UseCase.fAt (u : UseCase) (e : Env) : List Nat := hitClasses u.fcls (sig u.fconds e)

end BldFire
