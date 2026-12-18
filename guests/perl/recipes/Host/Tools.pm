package Host::Tools;

# The host's tools, called by name over the tool protocol (version 1) through Host::Door::call.
#
#     use Host::Tools;
#     my $region = Host::Tools->lookup_region(code => 'EMEA');
#     Host::Tools->help;
#     Host::Tools->call('help', topic => 'x');    # a tool whose name the package uses itself
#
# The first call sends one `list` frame and keeps the answer. Each call then sends one `call`
# frame with the arguments as a hash and returns the tool's value, decoded from JSON, or dies with
# a Host::Tools::Error whose kind names the failure. Bytes cross as Host::Tools::bytes($octets),
# and come back as a string of octets.

use strict;
use warnings;
use JSON::PP ();
use MIME::Base64 ();

our $VERSION = '0.1.0';
our $_cache;    # the tool list, asked once per session
our $AUTOLOAD;

my $PROTOCOL = 1;
my $NESTING  = 62;    # the most a call's arguments may nest: the frame, with its envelope, nests 64
my $frame    = 0;
my $json     = JSON::PP->new->utf8->allow_nonref;

sub _fail {
    my ($kind, $message) = @_;
    die Host::Tools::Error->new($kind, $message);
}

sub bytes {
    my ($octets) = @_;
    utf8::downgrade($octets, 1)
        or _fail('invalid_arguments', 'Host::Tools::bytes takes octets, not wide characters');
    return bless \$octets, 'Host::Tools::Bytes';
}

sub _encode {
    my ($value, $where, $depth) = @_;
    return $value if !ref $value;
    return $value if JSON::PP::is_bool($value);
    _fail('invalid_arguments', "$where nests deeper than $NESTING levels") if $depth >= $NESTING;
    if (ref $value eq 'Host::Tools::Bytes') {
        return { '$bytes' => MIME::Base64::encode_base64($$value, '') };
    }
    if (ref $value eq 'ARRAY') {
        my $i = 0;
        return [ map { _encode($_, $where . '[' . $i++ . ']', $depth + 1) } @$value ];
    }
    if (ref $value eq 'HASH') {
        _fail('invalid_arguments', qq($where: a hash with the key "\$bytes" would read as bytes))
            if exists $value->{'$bytes'};
        return { map { ($_ => _encode($value->{$_}, "$where\{$_\}", $depth + 1)) } keys %$value };
    }
    _fail('invalid_arguments', "$where is a " . ref($value) . ' reference, which has no JSON form');
}

sub _decode {
    my ($value) = @_;
    if (ref $value eq 'ARRAY') {
        return [ map { _decode($_) } @$value ];
    }
    if (ref $value eq 'HASH') {
        my @keys = keys %$value;
        if (@keys == 1 && $keys[0] eq '$bytes' && !ref $value->{'$bytes'}) {
            my $text = $value->{'$bytes'};
            die "not base64\n"
                unless $text =~ m{\A(?:[A-Za-z0-9+/]{4})*(?:[A-Za-z0-9+/]{2}==|[A-Za-z0-9+/]{3}=)?\z};
            return MIME::Base64::decode_base64($text);
        }
        return { map { ($_ => _decode($value->{$_})) } @keys };
    }
    return $value;
}

# One frame sent and its answer read: (ok, answer). Dies with "no door\n" when no host is bound,
# and with a message for an answer that breaks the protocol.
sub _exchange {
    my ($request) = @_;
    my $id = ++$frame;
    my $text = $json->encode({ v => $PROTOCOL, id => $id, %$request });
    my $raw = eval { Host::Door::call($text) };
    if (!defined $raw) {
        my $error = $@;
        die "no door\n" if $error =~ /no host door configured/;
        _fail('protocol', "the door failed: $error");
    }
    my $answer = eval { $json->decode($raw) };
    die "the answer is not JSON\n" unless defined $answer;
    die "the answer is not a protocol 1 object\n"
        unless ref $answer eq 'HASH' && defined $answer->{v} && !ref $answer->{v} && $answer->{v} =~ /\A[0-9]+\z/;
    die "the answer is protocol $answer->{v}, not $PROTOCOL\n" unless $answer->{v} == $PROTOCOL;
    die "the answer's id does not match the call\n"
        if defined $answer->{id} && (ref $answer->{id} || $answer->{id} ne $id);
    die "the answer has no ok\n" unless JSON::PP::is_bool($answer->{ok});
    return ($answer->{ok} ? 1 : 0, $answer);
}

sub _failure {
    my ($answer) = @_;
    my $error   = ref $answer->{error} eq 'HASH' ? $answer->{error} : {};
    my $kind    = defined $error->{kind} && !ref $error->{kind} ? $error->{kind} : 'tool_error';
    my $message = defined $error->{message} && !ref $error->{message} ? $error->{message} : '';
    return Host::Tools::Error->new($kind, $message);
}

sub _tools {
    return $_cache if $_cache;
    my ($ok, $answer) = eval { _exchange({ op => 'list' }) };
    if (!defined $ok) {
        my $error = $@;
        die $error if ref $error;
        _fail('protocol', 'this session has no tools: the caller passed none') if $error eq "no door\n";
        chomp $error;
        _fail('protocol', "the host's answer is not protocol 1: $error");
    }
    if (!$ok) {
        my $e = _failure($answer);
        _fail('protocol', 'the host refused the tool list (' . $e->kind . '): ' . $e->message);
    }
    _fail('protocol', "the host's answer is not protocol 1: it lists no tools")
        unless ref $answer->{tools} eq 'ARRAY';
    my (%by_name, @order);
    my $i = 0;
    for my $d (@{ $answer->{tools} }) {
        my $name = ref $d eq 'HASH' ? $d->{name} : undef;
        _fail('protocol', "the host's answer is not protocol 1: tool $i has no valid name")
            unless defined $name && !ref $name && $name =~ /\A[A-Za-z][A-Za-z0-9_]{0,63}\z/;
        _fail('protocol', "the host's answer is not protocol 1: two tools named $name")
            if $by_name{$name};
        $by_name{$name} = $d;
        push @order, $name;
        $i++;
    }
    $_cache = { by_name => \%by_name, order => \@order };
    return $_cache;
}

sub _call {
    my ($name, $args) = @_;
    my $encoded = _encode($args, "$name: arguments", 0);
    my ($ok, $answer) = eval { _exchange({ op => 'call', tool => $name, args => $encoded }) };
    if (!defined $ok) {
        my $error = $@;
        die $error if ref $error;
        _fail('protocol', 'no host is bound to the door') if $error eq "no door\n";
        chomp $error;
        _fail('protocol', "$name: $error");
    }
    die _failure($answer) unless $ok;
    my $value = eval { _decode($answer->{value}) };
    if (my $error = $@) {
        chomp $error;
        _fail('protocol', "$name: a \"\$bytes\" value is $error");
    }
    return $value;
}

sub _type {
    my ($s, $depth) = @_;
    $depth //= 0;
    return 'any' if ref $s ne 'HASH' || $depth > 8;
    return join(' | ', map { $json->encode($_) } @{ $s->{enum} }) if ref $s->{enum} eq 'ARRAY' && @{ $s->{enum} };
    for my $key (qw(anyOf oneOf)) {
        if (ref $s->{$key} eq 'ARRAY' && @{ $s->{$key} }) {
            my (%seen, @texts);
            for my $b (@{ $s->{$key} }) {
                my $t = _type($b, $depth + 1);
                push @texts, $t unless $seen{$t}++;
            }
            return join(' | ', @texts);
        }
    }
    my $t = $s->{type};
    return 'bytes' if defined $t && !ref $t && $t eq 'string' && ($s->{contentEncoding} // '') eq 'base64';
    return 'array' if defined $t && !ref $t && $t eq 'array';
    return 'hash'  if defined $t && !ref $t && $t eq 'object';
    return $t      if defined $t && !ref $t;
    return 'any';
}

# One tool as its call and description: `name(arg => type, optional? => type)`, the description,
# then each argument the schema describes.
sub _help_text {
    my ($d) = @_;
    my $s = ref $d->{inputSchema} eq 'HASH' ? $d->{inputSchema} : {};
    my $props = ref $s->{properties} eq 'HASH' ? $s->{properties} : {};
    my %required = map { ($_ => 1) } (ref $s->{required} eq 'ARRAY' ? @{ $s->{required} } : ());
    my @names = sort keys %$props;
    my @args = map { $_ . ($required{$_} ? '' : '?') . ' => ' . _type($props->{$_}) } @names;
    my @lines = ("$d->{name}(" . join(', ', @args) . ')');
    my $description = defined $d->{description} && !ref $d->{description} ? $d->{description} : '';
    $description =~ s/\A\s+|\s+\z//g;
    push @lines, map { "    $_" } split /\n/, $description if length $description;
    for my $n (@names) {
        my $said = ref $props->{$n} eq 'HASH' ? $props->{$n}{description} : undef;
        push @lines, "    $n: $said" if defined $said && !ref $said && length $said;
    }
    return join("\n", @lines);
}

sub help {
    my (undef, $name) = @_;
    my $tools = _tools();
    my @names = @{ $tools->{order} };
    if (defined $name) {
        _fail('unknown_tool', "no tool named $name; this session offers: " . (join(', ', @names) || 'none'))
            unless $tools->{by_name}{$name};
        @names = ($name);
    }
    print @names ? join("\n\n", map { _help_text($tools->{by_name}{$_}) } @names) . "\n" : "no tools\n";
    return;
}

sub tools {
    return @{ _tools()->{order} };
}

# Calls the tool $name with the arguments that follow, as name => value pairs or one hash
# reference. It reaches every tool, those whose names this package uses itself among them.
sub call {
    shift if @_ && !ref $_[0] && defined $_[0] && $_[0] eq __PACKAGE__;
    my $name = shift;
    _fail('invalid_arguments', 'call: name the tool first') unless defined $name && !ref $name;
    return _invoke($name, @_);
}

sub _invoke {
    my ($name, @args) = @_;
    my $tools = _tools();
    _fail('unknown_tool', "no tool named $name; this session offers: " . (join(', ', @{ $tools->{order} }) || 'none'))
        unless $tools->{by_name}{$name};
    my $args;
    if (@args == 1 && ref $args[0] eq 'HASH') {
        $args = $args[0];
    }
    elsif (@args % 2 == 0) {
        $args = {@args};
    }
    else {
        _fail('invalid_arguments', "$name: pass the arguments as name => value pairs");
    }
    return _call($name, $args);
}

# A tool by its own name. Names this package or Perl uses itself (help, call, tools, bytes, can,
# isa, DOES, VERSION, import, unimport, DESTROY, AUTOLOAD, and those that begin with an
# underscore) reach their own subs instead; call them with call.
sub AUTOLOAD {
    my $name = $AUTOLOAD;
    $name =~ s/.*:://;
    return if $name eq 'DESTROY';
    shift if @_ && !ref $_[0] && defined $_[0] && $_[0] eq __PACKAGE__;
    return _invoke($name, @_);
}

package Host::Tools::Error;

# A tool call that failed: its kind (protocol, unknown_tool, invalid_arguments, denied,
# tool_error, timeout, cancelled, too_large, or budget_exceeded) and its message.

use overload '""' => sub { $_[0]->{kind} . ': ' . $_[0]->{message} . "\n" }, fallback => 1;

sub new {
    my ($class, $kind, $message) = @_;
    return bless { kind => $kind, message => $message }, $class;
}

sub kind    { $_[0]->{kind} }
sub message { $_[0]->{message} }

1;
