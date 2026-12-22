import { useEffect, useRef } from "react";

interface Props {
  source: string;
  statement: string;
  /** Why the statement was held back, one reason per line. */
  reason: string;
  answer(run: boolean): void;
}

/** Asks before a statement that could do lasting damage runs. Cancel has the focus, so Enter never runs it. */
export function ConfirmDialog({ source, statement, reason, answer }: Props) {
  const dialog = useRef<HTMLDialogElement>(null);
  const cancel = useRef<HTMLButtonElement>(null);
  useEffect(() => { dialog.current?.showModal(); cancel.current?.focus(); }, []);
  return <dialog ref={dialog} className="dialog confirm-dialog" aria-labelledby="confirm-title" aria-describedby="confirm-reason" onCancel={event => { event.preventDefault(); answer(false); }}>
    <div className="confirm-dialog-body">
      <h2 id="confirm-title">Run this on {source}?</h2>
      <p id="confirm-reason">{reason}</p>
      <pre className="ai-code">{statement.trim()}</pre>
    </div>
    <footer className="dialog-foot"><span className="grow" /><button ref={cancel} type="button" className="btn" onClick={() => answer(false)}>Cancel</button><button type="button" className="btn primary" onClick={() => answer(true)}>Run anyway</button></footer>
  </dialog>;
}
