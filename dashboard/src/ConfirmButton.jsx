import { createSignal, onCleanup } from 'solid-js';

export default function ConfirmButton(props) {
  const [armed, setArmed] = createSignal(false);
  let timer;
  let deadline;
  function cancel() {
    clearTimeout(timer);
    window.removeEventListener('keydown', cancelOnEscape, true);
    setArmed(false);
  }
  function cancelOnEscape(event) {
    if (event.key === 'Escape') {
      event.preventDefault();
      cancel();
    }
  }
  onCleanup(() => {
    if (armed()) cancel();
  });
  function click() {
    if (armed() && Date.now() < deadline) {
      cancel();
      props.onConfirm();
      return;
    }
    clearTimeout(timer);
    deadline = Date.now() + 3000;
    setArmed(true);
    window.addEventListener('keydown', cancelOnEscape, true);
    timer = setTimeout(cancel, 3000);
  }
  return (
    <button
      type="button"
      class={props.class}
      data-confirm={armed() ? 'armed' : undefined}
      disabled={props.disabled}
      aria-busy={props.pending ? 'true' : undefined}
      onClick={click}
      onBlur={cancel}
    >
      {armed() ? props.question : props.children}
    </button>
  );
}
