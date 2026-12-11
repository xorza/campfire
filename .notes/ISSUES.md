# Issues

The issue log: every open problem of the project, under the step it waits for. The rules are in [AGENTS.md](../AGENTS.md#issue-log).

## Decide

- **Stats.** **Plan: R3.** A unit type's `upgrades` entry of no trigger loads whether `all` is set or not, and holds always with `all` and never without it: the second is an entry that does nothing, which the load takes silently. The question is whether such an entry is refused at the load or whether no trigger means always, whatever `all` says.

## Research

- **Navigation.** America's start dozer on Tournament Desert's base start, at (1004.8, −475.9) by its command center, ordered to repair the barracks at (874.8, −583.6), drives 10 m and arrives short at (995, −495), where no route leaves the buildings round it; the dozers its command center trained leave the base.
- **Navigation.** Two Crusaders ordered in one tick from America's base start on Tournament Desert to points 40 m or 100 m apart west of the map's middle: the second stops at a cell's center 32 m short of its goal, while ordered alone it stands at its goal.
- **Orders.** `AttackMove::walk_on` runs on the server alone, while `AttackMove` is sent predicted: a predicting client keeps an attack-move the server ended.

## Ready

