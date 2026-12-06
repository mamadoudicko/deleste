/// The balloon from the app icon, beside the name.
export function Brand() {
  return (
    <span data-tauri-drag-region className="flex flex-1 items-center gap-2 text-base font-bold tracking-tight">
      <svg viewBox="0 0 24 24" aria-hidden="true" className="pointer-events-none size-6">
        <rect width="24" height="24" rx="6.5" fill="var(--primary)" />
        <g fill="#fff" stroke="#fff">
          <ellipse cx="12" cy="9.6" rx="4.9" ry="5.6" stroke="none" />
          <path d="M11 16h2l-1-1.3z" stroke="none" />
          <path d="M12 16c1.3 1.2-1.1 2.2-.3 4" fill="none" strokeWidth="1" strokeLinecap="round" />
        </g>
        <ellipse cx="10.2" cy="7.5" rx="1" ry="1.4" fill="var(--primary)" opacity="0.55" />
      </svg>
      Deleste
    </span>
  );
}
