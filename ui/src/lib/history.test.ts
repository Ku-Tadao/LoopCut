import { describe, expect, it } from 'vitest'
import { History } from './history'

const at = (n: number) => ({ clips: [{ id: 'c1', in: n }] })

describe('undo history', () => {
  it('starts with nothing to undo or redo', () => {
    const history = new History(at(0))
    expect(history.undo()).toBeNull()
    expect(history.redo()).toBeNull()
  })

  it('steps back through the states it was told about and forward again', () => {
    const history = new History(at(0))
    history.record(at(1))
    history.record(at(2))
    expect(history.undo()).toEqual(at(1))
    expect(history.undo()).toEqual(at(0))
    expect(history.undo()).toBeNull()
    expect(history.redo()).toEqual(at(1))
    expect(history.redo()).toEqual(at(2))
    expect(history.redo()).toBeNull()
  })

  it('does not count the same state twice, however it arrives', () => {
    // A save by the window is reported twice: by the edit's answer and by the file watcher.
    const history = new History(at(0))
    history.record(at(1))
    history.record(at(1))
    history.record({ clips: [{ id: 'c1', in: 1 }] })
    expect(history.undo()).toEqual(at(0))
    expect(history.undo()).toBeNull()
  })

  it('counts a state that arrived from outside like any other', () => {
    const history = new History(at(0))
    history.record(at(1)) // the window's own edit
    history.record({ clips: [{ id: 'c1', in: 1 }, { id: 'c2', in: 5 }] }) // an agent adds a clip
    expect(history.undo()).toEqual(at(1))
    expect(history.undo()).toEqual(at(0))
  })

  it('drops what could be redone when something new happens', () => {
    const history = new History(at(0))
    history.record(at(1))
    history.record(at(2))
    history.undo()
    history.record(at(9))
    expect(history.redo()).toBeNull()
    expect(history.undo()).toEqual(at(1))
  })

  it('takes no step for the state an undo itself arrives at', () => {
    // Undo writes the old state to the file; the answer and the watcher then report it back.
    const history = new History(at(0))
    history.record(at(1))
    history.record(at(2))
    history.undo()
    history.record(at(1))
    history.record(at(1))
    expect(history.redo()).toEqual(at(2))
    expect(history.undo()).toEqual(at(1))
    expect(history.undo()).toEqual(at(0))
  })

  it('starts over for another project', () => {
    const history = new History(at(0))
    history.record(at(1))
    history.reset(at(7))
    expect(history.undo()).toBeNull()
    history.record(at(8))
    expect(history.undo()).toEqual(at(7))
  })
})
