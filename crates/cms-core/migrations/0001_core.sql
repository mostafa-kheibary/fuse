-- Fuse core schema.
--
-- Portable SQL: this file runs unchanged on SQLite and PostgreSQL. It only uses TEXT, BIGINT and DOUBLE
-- PRECISION columns. Ids (UUIDs), timestamps (RFC 3339 UTC) and JSON are TEXT, booleans are BIGINT 0/1,
-- and the application supplies ids and timestamps, so there are no database-generated defaults for them.
-- See crates/cms-core/src/db.rs.

CREATE TABLE users (
    id            TEXT PRIMARY KEY,
    email         TEXT NOT NULL,
    display_name  TEXT NOT NULL DEFAULT '',
    password_hash TEXT NOT NULL,
    active        BIGINT NOT NULL DEFAULT 1,
    email_verified BIGINT NOT NULL DEFAULT 0,
    profile       TEXT NOT NULL DEFAULT '{}',
    created_at    TEXT NOT NULL,
    updated_at    TEXT NOT NULL
);
CREATE UNIQUE INDEX users_email_lower_idx ON users (lower(email));

CREATE TABLE sessions (
    id          TEXT PRIMARY KEY,
    token_hash  TEXT NOT NULL UNIQUE,
    user_id     TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_agent  TEXT,
    created_at  TEXT NOT NULL,
    expires_at  TEXT NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions (user_id);
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

CREATE TABLE roles (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    system      BIGINT NOT NULL DEFAULT 0,
    created_at  TEXT NOT NULL
);

CREATE TABLE permissions (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE role_permissions (
    role_id       TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id TEXT NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE user_roles (
    user_id TEXT NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id TEXT NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE content_types (
    name       TEXT PRIMARY KEY,
    label      TEXT NOT NULL,
    fields     TEXT NOT NULL DEFAULT '[]',
    plugin_id  TEXT,
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);


CREATE TABLE content (
    id           TEXT PRIMARY KEY,
    content_type TEXT NOT NULL REFERENCES content_types(name) ON UPDATE CASCADE,
    slug         TEXT NOT NULL,
    title        TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','scheduled','published','archived')),
    excerpt      TEXT NOT NULL DEFAULT '',
    data         TEXT NOT NULL DEFAULT '{}',
    seo          TEXT NOT NULL DEFAULT '{}',
    author_id    TEXT REFERENCES users(id) ON DELETE SET NULL,
    publish_at   TEXT,
    published_at TEXT,
    created_at   TEXT NOT NULL,
    updated_at   TEXT NOT NULL,
    UNIQUE (content_type, slug)
);
CREATE INDEX content_status_idx ON content (content_type, status, published_at DESC);
CREATE INDEX content_schedule_idx ON content (publish_at) WHERE status = 'scheduled';

CREATE TABLE content_revisions (
    id         TEXT PRIMARY KEY,
    content_id TEXT NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    revision   BIGINT NOT NULL,
    snapshot   TEXT NOT NULL,
    author_id  TEXT REFERENCES users(id) ON DELETE SET NULL,
    created_at TEXT NOT NULL,
    UNIQUE (content_id, revision)
);

CREATE TABLE content_relationships (
    id       TEXT PRIMARY KEY,
    from_id  TEXT NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    to_id    TEXT NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    kind     TEXT NOT NULL DEFAULT 'related',
    position BIGINT NOT NULL DEFAULT 0,
    UNIQUE (from_id, to_id, kind)
);
CREATE INDEX content_rel_to_idx ON content_relationships (to_id);

CREATE TABLE categories (
    id          TEXT PRIMARY KEY,
    slug        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    parent_id   TEXT REFERENCES categories(id) ON DELETE SET NULL,
    created_at  TEXT NOT NULL
);
CREATE TABLE tags (
    id         TEXT PRIMARY KEY,
    slug       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE TABLE content_categories (
    content_id  TEXT NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    category_id TEXT NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    PRIMARY KEY (content_id, category_id)
);
CREATE TABLE content_tags (
    content_id TEXT NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    tag_id     TEXT NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (content_id, tag_id)
);

CREATE TABLE media (
    id            TEXT PRIMARY KEY,
    storage_key   TEXT NOT NULL UNIQUE,
    original_name TEXT NOT NULL,
    mime          TEXT NOT NULL,
    size          BIGINT NOT NULL,
    alt           TEXT NOT NULL DEFAULT '',
    metadata      TEXT NOT NULL DEFAULT '{}',
    uploaded_by   TEXT REFERENCES users(id) ON DELETE SET NULL,
    created_at    TEXT NOT NULL
);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

-- theme_settings: published value in `value`, unpublished edits in `draft`.
CREATE TABLE theme_settings (
    theme      TEXT NOT NULL,
    key        TEXT NOT NULL,
    value      TEXT,
    draft      TEXT,
    updated_at TEXT NOT NULL,
    PRIMARY KEY (theme, key)
);

CREATE TABLE plugins (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL DEFAULT '',
    version      TEXT NOT NULL DEFAULT '',
    active       BIGINT NOT NULL DEFAULT 0,
    status       TEXT NOT NULL DEFAULT 'installed',
    error        TEXT,
    manifest     TEXT NOT NULL DEFAULT '{}',
    installed_at TEXT NOT NULL,
    updated_at   TEXT NOT NULL
);
CREATE TABLE plugin_migrations (
    plugin_id  TEXT NOT NULL,
    name       TEXT NOT NULL,
    applied_at TEXT NOT NULL,
    PRIMARY KEY (plugin_id, name)
);
CREATE TABLE plugin_permissions (
    plugin_id  TEXT NOT NULL,
    capability TEXT NOT NULL,
    granted    BIGINT NOT NULL DEFAULT 0,
    granted_at TEXT,
    PRIMARY KEY (plugin_id, capability)
);

CREATE TABLE jobs (
    id           TEXT PRIMARY KEY,
    kind         TEXT NOT NULL,
    plugin_id    TEXT,
    payload      TEXT NOT NULL DEFAULT '{}',
    status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','running','done','failed','cancelled')),
    run_at       TEXT NOT NULL,
    attempts     BIGINT NOT NULL DEFAULT 0,
    max_attempts BIGINT NOT NULL DEFAULT 3,
    schedule     TEXT,
    last_error   TEXT,
    created_at   TEXT NOT NULL,
    started_at   TEXT,
    finished_at  TEXT
);
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status = 'pending';
CREATE TABLE job_logs (
    id         TEXT PRIMARY KEY,
    job_id     TEXT NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    level      TEXT NOT NULL DEFAULT 'info',
    message    TEXT NOT NULL,
    created_at TEXT NOT NULL
);
CREATE INDEX job_logs_job_idx ON job_logs (job_id);

CREATE TABLE audit_logs (
    id         TEXT PRIMARY KEY,
    user_id    TEXT REFERENCES users(id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    entity     TEXT NOT NULL DEFAULT '',
    entity_id  TEXT,
    details    TEXT NOT NULL DEFAULT '{}',
    created_at TEXT NOT NULL
);
CREATE INDEX audit_logs_created_idx ON audit_logs (created_at DESC);

-- Seeds: generic roles, core permissions, the built-in 'article' content type (blog).
INSERT INTO roles (id, name, description, system, created_at) VALUES
  ('72cde5dc-bc9c-5185-8498-086447fbcda4', 'administrator', 'Full access', 1, '2026-01-01T00:00:00.000Z'),
  ('da9351a2-b3f8-5062-a30d-937e6b187567', 'editor', 'Manage all content and media', 1, '2026-01-01T00:00:00.000Z'),
  ('c41c243b-3bd2-569e-bf70-5915e6464e9f', 'author', 'Create and edit own content', 1, '2026-01-01T00:00:00.000Z'),
  ('42894f71-5642-540f-9d80-f5afdcfbcf77', 'subscriber', 'Registered user without admin access', 1, '2026-01-01T00:00:00.000Z');

INSERT INTO permissions (id, name, description) VALUES
  ('972ad70f-83e5-5d6d-a808-e9ed0bc43a8c', 'admin.access', 'Access the administration panel'),
  ('70ecfe38-b422-5802-992e-a84b7d21d65d', 'users.read', 'View users'),
  ('0c1cd63f-326c-5672-b037-0005d2d30fb2', 'users.write', 'Create, edit and delete users'),
  ('7fe81f47-90f2-5ff4-a898-1279f7234329', 'roles.manage', 'Manage roles and permissions'),
  ('be0942d8-4df6-5429-8ea7-bf1aa8534e4a', 'content.read', 'View all content including drafts'),
  ('37c4f0dd-f3b8-5648-8666-a9de218595fd', 'content.create', 'Create content'),
  ('912ef08e-a65b-5403-bc7d-e722324676b3', 'content.update', 'Edit content'),
  ('462e8cc4-b03c-53cc-8fe5-a78cf506acd9', 'content.delete', 'Delete content'),
  ('d8a1624e-6f69-588d-979c-9afd4c055f18', 'content.publish', 'Publish content'),
  ('53c9ba00-42b3-5681-8e20-0e8419812d6c', 'content_types.manage', 'Manage content types'),
  ('fb67c50c-68c3-5fa0-ae72-34c76fffab2b', 'taxonomy.manage', 'Manage categories and tags'),
  ('8c0ab3ec-a5ca-5712-a2b1-aecf4b6f5001', 'media.read', 'View media library'),
  ('cbb715ab-a92a-509b-984f-1eb369fbd267', 'media.upload', 'Upload media'),
  ('18c5dd8b-b158-53dd-ad85-bd3fb776290c', 'media.delete', 'Delete media'),
  ('9c2e1ad6-e9c0-576d-83fb-876c23f13dd3', 'settings.read', 'View settings'),
  ('f993bd3e-8016-505d-811c-02f1343860a3', 'settings.write', 'Change settings'),
  ('25560831-851d-54b6-b60b-4e5fdd2c9d61', 'plugins.manage', 'Manage plugins'),
  ('6e4fbbd4-2e2d-55d6-b594-b0515690304d', 'themes.manage', 'Manage themes and edit theme content'),
  ('feff82d4-77c6-56b4-a6d0-46eab5e7cfde', 'audit.read', 'View audit logs'),
  ('b44410ca-9167-54d9-b75a-bde3e023bb83', 'jobs.manage', 'View and manage background jobs');

INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'administrator';
INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'editor'
   AND p.name IN ('admin.access','content.read','content.create','content.update','content.delete','content.publish','taxonomy.manage','media.read','media.upload','media.delete');
INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'author'
   AND p.name IN ('admin.access','content.read','content.create','content.update','media.read','media.upload');

INSERT INTO content_types (name, label, fields, created_at, updated_at) VALUES
  ('article', 'Articles', '[{"name":"title","type":"text","required":true},{"name":"body","type":"richtext"},{"name":"cover","type":"media"}]', '2026-01-01T00:00:00.000Z', '2026-01-01T00:00:00.000Z');

INSERT INTO settings (key, value, updated_at) VALUES
  ('site.title', '"Fuse"', '2026-01-01T00:00:00.000Z'),
  ('site.description', '""', '2026-01-01T00:00:00.000Z'),
  ('auth.allow_registration', 'false', '2026-01-01T00:00:00.000Z');
