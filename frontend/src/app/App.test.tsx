import { act, fireEvent, render, screen, within } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import { App } from './App';

describe('React shell behavior', () => {
  it('Given the app launches, when React renders, then each current workspace surface is available', () => {
    render(<App />);

    expect(screen.getByRole('heading', { name: 'Your workbench' })).toBeVisible();
    expect(screen.getByRole('heading', { name: 'Wiki' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'Your Compass' })).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'AI setup' })).toBeInTheDocument();
  });

  it('Given an empty workbench, when the shell renders, then direct Capture and Task entry remain available', () => {
    render(<App />);

    expect(screen.getByLabelText('Workbench entry')).toBeRequired();
    expect(screen.getByRole('radio', { name: 'Capture a thought' })).toBeChecked();
    expect(screen.getByRole('radio', { name: 'Register as a Task' })).not.toBeChecked();
  });

  it('Given AI setup, when it renders, then secrets and model routing remain separated', () => {
    render(<App />);

    expect(document.querySelector<HTMLInputElement>('#provider-key')?.type).toBe('password');
    expect(document.querySelectorAll('[data-advanced-task]')).toHaveLength(14);
    expect(screen.getByText(/never in the vault or app database/i)).toBeInTheDocument();
  });

  it('Given the Workbench is active, when Search is selected, then React owns the visible route', () => {
    render(<App />);

    const searchNavigation = document.querySelector<HTMLButtonElement>('[data-view="search"]');
    expect(searchNavigation).not.toBeNull();
    fireEvent.click(searchNavigation!);

    expect(document.querySelector('#search')).toHaveClass('active');
    expect(document.querySelector('#workbench')).not.toHaveClass('active');
    expect(searchNavigation).toHaveClass('active');
  });

  it('opens Wiki from the global answer notification', () => {
    render(<App />);
    fireEvent.click(document.querySelector<HTMLButtonElement>('[data-view="notepad"]')!);
    act(()=>window.dispatchEvent(new CustomEvent('llm-wiki:open-wiki-answer',{detail:{sessionId:'session',turnId:'turn'}})));
    expect(document.querySelector('#search')).toHaveClass('active');
  });

  it('opens Notepad from the sidebar and focuses its one writing field', () => {
    render(<App />);
    fireEvent.click(screen.getByRole('button', { name: 'Notepad' }));
    expect(screen.getByRole('textbox', { name: 'Notepad' })).toHaveFocus();
    expect(screen.getByRole('button', { name: 'Notepad' })).toHaveAttribute('aria-current', 'page');
  });

  it('keeps one main navigation before the page content across all actual App routes', () => {
    render(<App />);
    const shell = document.querySelector('.app')!;
    const rail = shell.firstElementChild!;
    const main = rail.nextElementSibling!;
    const nav = within(rail as HTMLElement).getByRole('navigation');
    const controls = within(nav).getAllByRole('button');
    const menu = controls.map(button => button.textContent);
    for (const route of ['workbench', 'compass', 'search', 'ai-setup']) {
      const control = controls.find(button => button.dataset.view === route)!;
      control.focus();
      fireEvent.click(control);
      expect(document.querySelector(`#${route}`)).toHaveClass('active');
      expect(shell.firstElementChild).toBe(rail);
      expect(rail.nextElementSibling).toBe(main);
      expect(main.tagName).toBe('MAIN');
      expect(within(rail as HTMLElement).getByRole('navigation')).toBe(nav);
      expect(within(nav).getAllByRole('button').map(button => button.textContent)).toEqual(menu);
      expect(control).toHaveFocus();
      expect(nav.querySelectorAll('[aria-current="page"]')).toHaveLength(1);
      expect(control).toHaveAttribute('aria-current', 'page');
    }
  });

});
