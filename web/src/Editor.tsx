import React, { useEffect, useRef, useState } from "react";
type Saved = { title: string; id: string; note: string; time: string };
export function Editor({
  item,
  close,
  submit,
  error,
  busy,
}: {
  item: Saved;
  close: () => void;
  submit: (op: string, fields: Record<string, unknown>) => void;
  error: string;
  busy: boolean;
}) {
  const ref = useRef<HTMLDialogElement>(null);
  const [title, setTitle] = useState(item.title),
    [note, setNote] = useState(item.note),
    [confirm, setConfirm] = useState(""),
    [remove, setRemove] = useState(false);
  useEffect(() => {
    ref.current?.showModal();
  }, []);
  return (
    <dialog
      ref={ref}
      onCancel={(e) => {
        e.preventDefault();
        if (!busy) close();
      }}
    >
      <form
        className="editor"
        onSubmit={(e) => {
          e.preventDefault();
          if (!busy)
            submit(remove ? "delete" : "annotate", {
              source: item.id,
              original: item.title,
              originalNote: item.note,
              title: title.trim(),
              note,
              confirm,
            });
        }}
      >
        <h2>{remove ? "Удалить снимок?" : "Свойства снимка"}</h2>
        <small>{item.time}</small>
        {remove ? (
          <>
            <p>
              Замеры, метки и заметка будут удалены из библиотеки. Введи точное
              название снимка для подтверждения.
            </p>
            <strong>{item.title}</strong>
            <input
              aria-label="Подтверждение удаления"
              autoComplete="off"
              value={confirm}
              onChange={(e) => setConfirm(e.target.value)}
            />
          </>
        ) : (
          <>
            <label>
              Название
              <input
                maxLength={120}
                value={title}
                onChange={(e) => setTitle(e.target.value)}
              />
            </label>
            <label>
              Локальная заметка
              <textarea
                rows={6}
                maxLength={2000}
                value={note}
                onChange={(e) => setNote(e.target.value)}
              />
            </label>
          </>
        )}
        {error && <p role="alert">{error}</p>}
        <div>
          <button type="button" disabled={busy} onClick={close}>
            Отмена
          </button>
          {!remove && (
            <button
              type="button"
              className="danger"
              disabled={busy}
              onClick={() => setRemove(true)}
            >
              Удалить…
            </button>
          )}
          <button
            type="submit"
            className={remove ? "danger" : "primary"}
            disabled={busy || (remove ? confirm !== item.title : !title.trim())}
          >
            {remove ? "Удалить снимок" : "Сохранить"}
          </button>
        </div>
      </form>
    </dialog>
  );
}
