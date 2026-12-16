import { describe, expect, it } from 'vitest'
import { allBoardsRows, showsAllBoards } from './allBoards'

describe('the all-boards view', () => {
  it('applies only with the setting on and more than four players', () => {
    expect(showsAllBoards(true, 5)).toBe(true)
    expect(showsAllBoards(true, 4)).toBe(false)
    expect(showsAllBoards(false, 10)).toBe(false)
  })

  const seats = (n: number) => Array.from({ length: n }, (_, i) => ({ playerId: `p${i}` }))
  const ids = (list: { playerId: string }[]) => list.map((p) => p.playerId)

  it('seats me bottom-left and the others clockwise in turn order', () => {
    const rows = allBoardsRows(seats(6), 'p2')
    expect(ids(rows.top)).toEqual(['p3', 'p4', 'p5'])
    expect(ids(rows.bottom)).toEqual(['p2', 'p1', 'p0'])
  })

  it('shows every player, up to ten', () => {
    for (let n = 5; n <= 10; n++) {
      const rows = allBoardsRows(seats(n), 'p0')
      expect([...ids(rows.top), ...ids(rows.bottom)].sort()).toEqual(ids(seats(n)).sort())
      expect(rows.top.length).toBe(Math.ceil(n / 2))
    }
  })

  it('a spectator starts from the first player', () => {
    expect(ids(allBoardsRows(seats(5)).bottom)[0]).toBe('p0')
  })

  it('an empty game has no seats', () => {
    expect(allBoardsRows([])).toEqual({ top: [], bottom: [] })
  })
})
