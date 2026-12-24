import { ChangeDetectionStrategy, Component, inject } from '@angular/core';
import { type AppTheme, ThemeService } from './theme';

/** Picks System, Light or Dark. */
@Component({
  selector: 'app-theme-picker',
  changeDetection: ChangeDetectionStrategy.OnPush,
  template: `
    <select #picker aria-label="Theme" (change)="pick(picker.value)">
      @for (option of options; track option.value) {
        <option [value]="option.value" [selected]="option.value === service.theme()">{{ option.label }}</option>
      }
    </select>
  `,
  styles: `
    select { height: 32px; padding: 0 8px; border: 1px solid var(--border); border-radius: var(--notare-radius-control); background: var(--raised); color: inherit; font: inherit; font-size: 14px; }
  `,
})
export class ThemePickerComponent {
  protected readonly service = inject(ThemeService);
  protected readonly options: { value: AppTheme; label: string }[] = [
    { value: 'system', label: 'System' },
    { value: 'light', label: 'Light' },
    { value: 'dark', label: 'Dark' },
  ];

  protected pick(value: string): void {
    this.service.theme.set(value as AppTheme);
  }
}
