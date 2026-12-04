// Readable names for audit log actions written by the server (audit::log calls in crates/).
const ACTIONS: Record<string, string> = {
  'auth.login': 'Signed in',
  'auth.login_failed': 'Failed sign-in attempt',
  'auth.password_changed': 'Changed their password',
  'user.registered': 'Registered an account',
  'user.created': 'Created a user',
  'user.updated': 'Updated a user',
  'user.deleted': 'Deleted a user',
  'user.roles_set': 'Changed a user’s roles',
  'role.created': 'Created a role',
  'role.updated': 'Changed a role’s permissions',
  'role.deleted': 'Deleted a role',
  'content.created': 'Created content',
  'content.updated': 'Edited content',
  'content.published': 'Published content',
  'content.unpublished': 'Unpublished content',
  'content.deleted': 'Deleted content',
  'content.restored': 'Restored a revision',
  'content_type.saved': 'Saved a content type',
  'content_type.deleted': 'Deleted a content type',
  'category.created': 'Created a category',
  'media.uploaded': 'Uploaded a file',
  'media.deleted': 'Deleted a file',
  'settings.updated': 'Changed settings',
  'plugin.installed': 'Installed a plugin',
  'plugin.upgraded': 'Upgraded a plugin',
  'plugin.uninstalled': 'Uninstalled a plugin',
  'theme.installed': 'Installed a theme',
  'theme.upgraded': 'Upgraded a theme',
  'theme.deleted': 'Deleted a theme'
};
export function describeAction(a: string) {
  if (ACTIONS[a]) return ACTIONS[a];
  const [obj, verb = ''] = a.split('.');
  const s = `${verb.replace(/_/g, ' ')} ${obj.replace(/_/g, ' ')}`.trim();
  return s.charAt(0).toUpperCase() + s.slice(1);
}
/** Action prefixes offered as audit filters (the API filters by prefix). */
export const ACTION_GROUPS: { value: string; label: string }[] = [
  { value: 'content.', label: 'Content' },
  { value: 'content_type.', label: 'Content types' },
  { value: 'media.', label: 'Media' },
  { value: 'category.', label: 'Categories' },
  { value: 'user.', label: 'Users' },
  { value: 'role.', label: 'Roles' },
  { value: 'auth.', label: 'Sign-ins and passwords' },
  { value: 'settings.', label: 'Settings' },
  { value: 'plugin.', label: 'Plugins' },
  { value: 'theme.', label: 'Themes' }
];

/** Plugin capabilities (crates/cms-plugins/src/manifest.rs KNOWN_CAPABILITIES) in plain words. */
export const CAPABILITIES: Record<string, string> = {
  'database.read': 'Read its own database tables',
  'database.write': 'Create and change its own database tables',
  'routes.register': 'Add API routes under /api/p/',
  'content.register': 'Register content types',
  'admin.register': 'Add pages, navigation and widgets to this admin',
  'events.subscribe': 'Run code when site events happen',
  'events.emit': 'Send its own events',
  'jobs.register': 'Run scheduled background jobs',
  'media.read': 'Read the media library',
  'http.outbound': 'Make requests to other websites',
  'roles.grant': 'Grant permissions to roles'
};

export const shortId = (id?: string | null) => (id ? (id.length > 12 ? id.slice(0, 8) : id) : '');
