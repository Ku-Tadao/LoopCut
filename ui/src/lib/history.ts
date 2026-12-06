// The session's undo history: the states the project has been in, in order. It knows nothing of
// where a state came from, so the window's own edits and changes made on disk by an agent or the
// command line are steps like any other.

export class History<T> {
  private past: T[] = []
  private present: T
  private future: T[] = []

  constructor(first: T) {
    this.present = first
  }

  /** Forgets everything and starts from `first` (another project was opened). */
  reset(first: T) {
    this.past = []
    this.future = []
    this.present = first
  }

  /**
   * Notes that the project is now in `state`. The state it is already in is no step: one save is
   * reported twice (by the edit's answer and by the file watcher), and so is an undo's result.
   */
  record(state: T) {
    if (JSON.stringify(state) === JSON.stringify(this.present)) return
    this.past.push(this.present)
    this.present = state
    this.future = []
  }

  /** The state to go back to, or null at the beginning. */
  undo(): T | null {
    const back = this.past.pop()
    if (back === undefined) return null
    this.future.push(this.present)
    this.present = back
    return back
  }

  /** The state to go forward to, or null at the end. */
  redo(): T | null {
    const ahead = this.future.pop()
    if (ahead === undefined) return null
    this.past.push(this.present)
    this.present = ahead
    return ahead
  }
}
