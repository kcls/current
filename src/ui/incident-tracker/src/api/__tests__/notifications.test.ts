import { describe, it, expect, vi, beforeEach } from 'vitest';
import { notifyPost } from '../client';
import { notificationsApi } from '../notifications';

vi.mock('../client', () => ({
  notifyPost: vi.fn(),
}));

const post = vi.mocked(notifyPost);

// The inbox is shared by every Odo app: the bell must ask for, and clear,
// only Current's own notifications.
describe('notificationsApi', () => {
  beforeEach(() => {
    post.mockReset();
    post.mockResolvedValue({ notifications: [], total: 0, unread_count: 0 });
  });

  it('lists only Current notifications', async () => {
    await notificationsApi.list({ limit: 10, offset: 20 });
    expect(post).toHaveBeenCalledWith('/inbox/list', {
      limit: 10,
      offset: 20,
      source_service: 'current',
    });
  });

  it('marks only Current notifications read', async () => {
    await notificationsApi.markAllRead();
    expect(post).toHaveBeenCalledWith('/inbox/mark-all-read', { source_service: 'current' });
  });

  it('dismisses only Current notifications', async () => {
    await notificationsApi.dismissAll();
    expect(post).toHaveBeenCalledWith('/inbox/dismiss-all', { source_service: 'current' });
  });
});
