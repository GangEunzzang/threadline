# 개발 규칙

목차: [에러 코드](#1-error-code-규칙) · [이름](#12-이름-짓기) · [상태](#3-배송-상태-전이) · [스캐너](#dock-9x-스캐너-연동-beta) · [FAQ](#faq-1)

## 1. Error code 규칙

모든 오류는 `DEPOT-` 로 시작하는 코드를 갖는다.

### 1.2 이름 짓기

조회 함수는 `find_*`, 없으면 오류를 내는 함수는 `get_*` 로 쓴다.

## 3. 배송 상태 전이

`booked` → `packed` → `delivered`. 자세한 표는 [가이드](ja/guide.md#3-状態の遷移)에 있다.

## DOCK-9X 스캐너 연동 (beta)

스캐너 로그는 `api/scanners/admin.py` 로 들어온다.

## FAQ

## FAQ

두 번째 FAQ 는 운영팀용이다.
