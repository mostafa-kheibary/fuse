-- Fuse core schema (spec section 16)

CREATE TABLE users (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email         TEXT NOT NULL,
    display_name  TEXT NOT NULL DEFAULT '',
    password_hash TEXT NOT NULL,
    active        BOOLEAN NOT NULL DEFAULT TRUE,
    email_verified BOOLEAN NOT NULL DEFAULT FALSE,
    profile       JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE UNIQUE INDEX users_email_lower_idx ON users (lower(email));

CREATE TABLE sessions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    token_hash  TEXT NOT NULL UNIQUE,
    user_id     UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    user_agent  TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    expires_at  TIMESTAMPTZ NOT NULL
);
CREATE INDEX sessions_user_idx ON sessions (user_id);
CREATE INDEX sessions_expires_idx ON sessions (expires_at);

CREATE TABLE roles (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT '',
    system      BOOLEAN NOT NULL DEFAULT FALSE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE permissions (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name        TEXT NOT NULL UNIQUE,
    description TEXT NOT NULL DEFAULT ''
);

CREATE TABLE role_permissions (
    role_id       UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    permission_id UUID NOT NULL REFERENCES permissions(id) ON DELETE CASCADE,
    PRIMARY KEY (role_id, permission_id)
);

CREATE TABLE user_roles (
    user_id UUID NOT NULL REFERENCES users(id) ON DELETE CASCADE,
    role_id UUID NOT NULL REFERENCES roles(id) ON DELETE CASCADE,
    PRIMARY KEY (user_id, role_id)
);

CREATE TABLE content_types (
    name       TEXT PRIMARY KEY,
    label      TEXT NOT NULL,
    fields     JSONB NOT NULL DEFAULT '[]'::jsonb,
    plugin_id  TEXT,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);


CREATE TABLE content (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    content_type TEXT NOT NULL REFERENCES content_types(name) ON UPDATE CASCADE,
    slug         TEXT NOT NULL,
    title        TEXT NOT NULL,
    status       TEXT NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','scheduled','published','archived')),
    excerpt      TEXT NOT NULL DEFAULT '',
    data         JSONB NOT NULL DEFAULT '{}'::jsonb,
    seo          JSONB NOT NULL DEFAULT '{}'::jsonb,
    author_id    UUID REFERENCES users(id) ON DELETE SET NULL,
    publish_at   TIMESTAMPTZ,
    published_at TIMESTAMPTZ,
    search       TSVECTOR,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (content_type, slug)
);
CREATE INDEX content_status_idx ON content (content_type, status, published_at DESC);
CREATE INDEX content_search_idx ON content USING GIN (search);
CREATE INDEX content_schedule_idx ON content (publish_at) WHERE status = 'scheduled';

CREATE FUNCTION content_search_update() RETURNS trigger AS $$
BEGIN
    NEW.search := to_tsvector('simple',
        coalesce(NEW.title,'') || ' ' || coalesce(NEW.excerpt,'') || ' ' || coalesce(NEW.data::text,''));
    RETURN NEW;
END;
$$ LANGUAGE plpgsql;
CREATE TRIGGER content_search_trg BEFORE INSERT OR UPDATE ON content
    FOR EACH ROW EXECUTE FUNCTION content_search_update();

CREATE TABLE content_revisions (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    content_id UUID NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    revision   INT NOT NULL,
    snapshot   JSONB NOT NULL,
    author_id  UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    UNIQUE (content_id, revision)
);

CREATE TABLE content_relationships (
    id       UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    from_id  UUID NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    to_id    UUID NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    kind     TEXT NOT NULL DEFAULT 'related',
    position INT NOT NULL DEFAULT 0,
    UNIQUE (from_id, to_id, kind)
);
CREATE INDEX content_rel_to_idx ON content_relationships (to_id);

CREATE TABLE categories (
    id          UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug        TEXT NOT NULL UNIQUE,
    name        TEXT NOT NULL,
    description TEXT NOT NULL DEFAULT '',
    parent_id   UUID REFERENCES categories(id) ON DELETE SET NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE tags (
    id         UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    slug       TEXT NOT NULL UNIQUE,
    name       TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE content_categories (
    content_id  UUID NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    category_id UUID NOT NULL REFERENCES categories(id) ON DELETE CASCADE,
    PRIMARY KEY (content_id, category_id)
);
CREATE TABLE content_tags (
    content_id UUID NOT NULL REFERENCES content(id) ON DELETE CASCADE,
    tag_id     UUID NOT NULL REFERENCES tags(id) ON DELETE CASCADE,
    PRIMARY KEY (content_id, tag_id)
);

CREATE TABLE media (
    id            UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    storage_key   TEXT NOT NULL UNIQUE,
    original_name TEXT NOT NULL,
    mime          TEXT NOT NULL,
    size          BIGINT NOT NULL,
    alt           TEXT NOT NULL DEFAULT '',
    metadata      JSONB NOT NULL DEFAULT '{}'::jsonb,
    uploaded_by   UUID REFERENCES users(id) ON DELETE SET NULL,
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE settings (
    key        TEXT PRIMARY KEY,
    value      JSONB NOT NULL,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- theme_settings: published value in `value`, unpublished edits in `draft`.
CREATE TABLE theme_settings (
    theme      TEXT NOT NULL,
    key        TEXT NOT NULL,
    value      JSONB,
    draft      JSONB,
    updated_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (theme, key)
);

CREATE TABLE plugins (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL DEFAULT '',
    version      TEXT NOT NULL DEFAULT '',
    active       BOOLEAN NOT NULL DEFAULT FALSE,
    status       TEXT NOT NULL DEFAULT 'installed',
    error        TEXT,
    manifest     JSONB NOT NULL DEFAULT '{}'::jsonb,
    installed_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at   TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE TABLE plugin_migrations (
    plugin_id  TEXT NOT NULL,
    name       TEXT NOT NULL,
    applied_at TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (plugin_id, name)
);
CREATE TABLE plugin_permissions (
    plugin_id  TEXT NOT NULL,
    capability TEXT NOT NULL,
    granted    BOOLEAN NOT NULL DEFAULT FALSE,
    granted_at TIMESTAMPTZ,
    PRIMARY KEY (plugin_id, capability)
);

CREATE TABLE jobs (
    id           UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    kind         TEXT NOT NULL,
    plugin_id    TEXT,
    payload      JSONB NOT NULL DEFAULT '{}'::jsonb,
    status       TEXT NOT NULL DEFAULT 'pending' CHECK (status IN ('pending','running','done','failed','cancelled')),
    run_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    attempts     INT NOT NULL DEFAULT 0,
    max_attempts INT NOT NULL DEFAULT 3,
    schedule     TEXT,
    last_error   TEXT,
    created_at   TIMESTAMPTZ NOT NULL DEFAULT now(),
    started_at   TIMESTAMPTZ,
    finished_at  TIMESTAMPTZ
);
CREATE INDEX jobs_due_idx ON jobs (run_at) WHERE status = 'pending';
CREATE TABLE job_logs (
    id         BIGSERIAL PRIMARY KEY,
    job_id     UUID NOT NULL REFERENCES jobs(id) ON DELETE CASCADE,
    level      TEXT NOT NULL DEFAULT 'info',
    message    TEXT NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX job_logs_job_idx ON job_logs (job_id);

CREATE TABLE audit_logs (
    id         BIGSERIAL PRIMARY KEY,
    user_id    UUID REFERENCES users(id) ON DELETE SET NULL,
    action     TEXT NOT NULL,
    entity     TEXT NOT NULL DEFAULT '',
    entity_id  TEXT,
    details    JSONB NOT NULL DEFAULT '{}'::jsonb,
    created_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
CREATE INDEX audit_logs_created_idx ON audit_logs (created_at DESC);

-- Seeds: generic roles, core permissions, the built-in 'article' content type (blog).
INSERT INTO roles (name, description, system) VALUES
  ('administrator', 'Full access', TRUE),
  ('editor', 'Manage all content and media', TRUE),
  ('author', 'Create and edit own content', TRUE),
  ('subscriber', 'Registered user without admin access', TRUE);

INSERT INTO permissions (name, description) VALUES
  ('admin.access','Access the administration panel'),
  ('users.read','View users'),
  ('users.write','Create, edit and delete users'),
  ('roles.manage','Manage roles and permissions'),
  ('content.read','View all content including drafts'),
  ('content.create','Create content'),
  ('content.update','Edit content'),
  ('content.delete','Delete content'),
  ('content.publish','Publish content'),
  ('content_types.manage','Manage content types'),
  ('taxonomy.manage','Manage categories and tags'),
  ('media.read','View media library'),
  ('media.upload','Upload media'),
  ('media.delete','Delete media'),
  ('settings.read','View settings'),
  ('settings.write','Change settings'),
  ('plugins.manage','Manage plugins'),
  ('themes.manage','Manage themes and edit theme content'),
  ('audit.read','View audit logs'),
  ('jobs.manage','View and manage background jobs');

INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'administrator';
INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'editor'
   AND p.name IN ('admin.access','content.read','content.create','content.update','content.delete','content.publish','taxonomy.manage','media.read','media.upload','media.delete');
INSERT INTO role_permissions (role_id, permission_id)
  SELECT r.id, p.id FROM roles r, permissions p WHERE r.name = 'author'
   AND p.name IN ('admin.access','content.read','content.create','content.update','media.read','media.upload');

INSERT INTO content_types (name, label, fields) VALUES
  ('article', 'Articles', '[
    {"name":"title","type":"text","required":true},
    {"name":"body","type":"richtext"},
    {"name":"cover","type":"media"}
  ]'::jsonb);

INSERT INTO settings (key, value) VALUES
  ('site.title', '"Fuse"'::jsonb),
  ('site.description', '""'::jsonb),
  ('auth.allow_registration', 'false'::jsonb);
